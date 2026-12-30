//! The game's console output. Minecraft's own logging config prints every
//! message as a log4j XML event (meant for a launcher to read), four or more
//! lines each. They're turned back into the usual "[time] [thread/LEVEL]:"
//! lines here, so the console is readable and holds four times as much.

use tokio::io::{AsyncBufRead, AsyncBufReadExt};

/// The next line of output, or None once the stream ends. Older Java versions
/// print in the computer's own encoding instead of UTF-8, so a line can hold
/// any bytes. That must never end the reading: the console would stay stuck
/// for the rest of the game.
pub async fn next_line(from: &mut (impl AsyncBufRead + Unpin)) -> Option<String> {
    let mut buf = Vec::new();
    match from.read_until(b'\n', &mut buf).await {
        Ok(n) if n > 0 => {}
        _ => return None,
    }
    if buf.ends_with(b"\n") {
        buf.pop();
        if buf.ends_with(b"\r") {
            buf.pop();
        }
    }
    Some(String::from_utf8(buf).unwrap_or_else(|e| decode_local(e.as_bytes())))
}

/// Text in the computer's own encoding (Windows-1252 on an English one).
#[cfg(windows)]
fn decode_local(bytes: &[u8]) -> String {
    use windows_sys::Win32::Globalization::{MultiByteToWideChar, CP_ACP};
    let lossy = || String::from_utf8_lossy(bytes).into_owned();
    let Ok(len) = i32::try_from(bytes.len()) else { return lossy() };
    // Never more UTF-16 units than there were bytes.
    let mut wide = vec![0u16; bytes.len()];
    let n = unsafe { MultiByteToWideChar(CP_ACP, 0, bytes.as_ptr(), len, wide.as_mut_ptr(), len) };
    if n <= 0 {
        return lossy();
    }
    String::from_utf16_lossy(&wide[..n as usize])
}

#[cfg(not(windows))]
fn decode_local(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Reads one stream (stdout or stderr) a line at a time.
#[derive(Default)]
pub struct Reader {
    event: Option<String>,
    lines: usize,
}

/// An event this long is not what we think it is; show it as it came.
const MAX_EVENT_LINES: usize = 5000;

impl Reader {
    /// Take one line of output and return the lines to show: none while in
    /// the middle of an event, all of its lines once it ends.
    pub fn feed(&mut self, line: String) -> Vec<String> {
        if let Some(event) = self.event.as_mut() {
            event.push('\n');
            event.push_str(&line);
            self.lines += 1;
            if line.contains("</log4j:Event>") {
                let event = self.event.take().unwrap_or_default();
                return parse(&event).unwrap_or_else(|| event.lines().map(String::from).collect());
            }
            if self.lines > MAX_EVENT_LINES {
                return self.flush();
            }
            return vec![];
        }
        if line.trim_start().starts_with("<log4j:Event ") {
            if line.contains("</log4j:Event>") {
                return parse(&line).unwrap_or_else(|| vec![line]);
            }
            self.event = Some(line);
            self.lines = 1;
            return vec![];
        }
        vec![line]
    }

    /// What's left when the stream ends (an event cut off half way).
    pub fn flush(&mut self) -> Vec<String> {
        self.event.take().map(|e| e.lines().map(String::from).collect()).unwrap_or_default()
    }
}

fn parse(event: &str) -> Option<Vec<String>> {
    let start = event.find("<log4j:Event ")?;
    let tag = &event[start..start + event[start..].find('>')?];
    let attr = |name: &str| {
        let key = format!(" {name}=\"");
        let from = tag.find(&key)? + key.len();
        Some(unescape(&tag[from..from + tag[from..].find('"')?]))
    };
    let level = attr("level").unwrap_or_default();
    let thread = attr("thread").unwrap_or_default();
    let time = attr("timestamp")
        .and_then(|t| t.parse::<i64>().ok())
        .and_then(chrono::DateTime::from_timestamp_millis)
        .map(|t| t.with_timezone(&chrono::Local).format("%H:%M:%S").to_string())
        .unwrap_or_default();
    let message = section(event, "log4j:Message")?;
    let mut out = Vec::new();
    let mut lines = message.lines();
    out.push(format!("[{time}] [{thread}/{level}]: {}", lines.next().unwrap_or_default().trim_end()));
    out.extend(lines.map(|l| l.trim_end().to_string()));
    if let Some(thrown) = section(event, "log4j:Throwable") {
        out.extend(thrown.lines().map(|l| l.trim_end().to_string()).filter(|l| !l.is_empty()));
    }
    Some(out)
}

/// The text inside <name>...</name>: its CDATA sections joined (log4j splits
/// one wherever the text itself contains "]]>"), or the escaped text.
fn section(event: &str, name: &str) -> Option<String> {
    let open = format!("<{name}>");
    let from = event.find(&open)? + open.len();
    let body = &event[from..from + event[from..].find(&format!("</{name}>"))?];
    if !body.contains("<![CDATA[") {
        return Some(unescape(body));
    }
    let mut out = String::new();
    let mut rest = body;
    while let Some(i) = rest.find("<![CDATA[") {
        rest = &rest[i + 9..];
        let end = rest.find("]]>").unwrap_or(rest.len());
        out.push_str(&rest[..end]);
        rest = &rest[(end + 3).min(rest.len())..];
    }
    Some(out)
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#39;", "'").replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed_all(text: &str) -> Vec<String> {
        let mut r = Reader::default();
        let mut out: Vec<String> = text.lines().flat_map(|l| r.feed(l.to_string())).collect();
        out.extend(r.flush());
        out
    }

    #[tokio::test]
    async fn keeps_reading_after_text_that_isnt_utf8() {
        let mut from: &[u8] = b"first\r\nCrop Things\x99.\r\n\n\xa7eJourneyMap\ncaf\xc3\xa9\nlast";
        let mut out = Vec::new();
        while let Some(l) = next_line(&mut from).await {
            out.push(l);
        }
        assert_eq!(out.len(), 6, "{out:?}");
        assert_eq!(out[0], "first");
        assert!(out[1].starts_with("Crop Things"));
        assert_eq!((out[2].as_str(), out[4].as_str(), out[5].as_str()), ("", "caf\u{e9}", "last"));
    }

    /// Reads a real log: PEAK_TEST_LOG=<file> cargo test --lib -- --ignored --nocapture reads_a_whole_log
    #[tokio::test]
    #[ignore]
    async fn reads_a_whole_log() {
        let bytes = std::fs::read(std::env::var("PEAK_TEST_LOG").unwrap()).unwrap();
        let (mut from, mut n) = (&bytes[..], 0);
        while let Some(l) = next_line(&mut from).await {
            n += 1;
            if !l.is_ascii() && l.len() < 200 {
                println!("{n}: {l}");
            }
        }
        println!("{n} lines read");
        assert_eq!(n, bytes.split_inclusive(|b| *b == b'\n').count());
    }

    #[test]
    fn turns_events_into_lines() {
        let out = feed_all(
            "<log4j:Event logger=\"obe\" timestamp=\"1796877438532\" level=\"WARN\" thread=\"Render thread\">\n  \
             <log4j:Message><![CDATA[Inconsistent BlockEntityType for <sign>]]></log4j:Message>\n\
             </log4j:Event>\n\
             plain line\n\
             <log4j:Event logger=\"x\" timestamp=\"1796877438532\" level=\"ERROR\" thread=\"main &amp; co\">\n  \
             <log4j:Message><![CDATA[two\nlines]]></log4j:Message>\n  \
             <log4j:Throwable><![CDATA[java.lang.Exception: boom\n\tat a.b(C.java:1)\n]]></log4j:Throwable>\n\
             </log4j:Event>",
        );
        assert_eq!(out.len(), 6, "{out:?}");
        assert!(out[0].ends_with("[Render thread/WARN]: Inconsistent BlockEntityType for <sign>"), "{}", out[0]);
        assert!(out[0].starts_with('[') && out[0].as_bytes()[9] == b']');
        assert_eq!(out[1], "plain line");
        assert!(out[2].ends_with("[main & co/ERROR]: two"));
        assert_eq!(&out[3..], ["lines", "java.lang.Exception: boom", "\tat a.b(C.java:1)"]);
    }

    #[test]
    fn joins_split_cdata_and_keeps_broken_events() {
        let out = feed_all("<log4j:Event level=\"INFO\" thread=\"t\" timestamp=\"0\"><log4j:Message><![CDATA[a]]]]><![CDATA[>b]]></log4j:Message></log4j:Event>");
        assert!(out[0].ends_with("[t/INFO]: a]]>b"), "{out:?}");
        // Cut off before it ended: shown as it came.
        let out = feed_all("<log4j:Event level=\"INFO\" thread=\"t\" timestamp=\"0\">\n<log4j:Message><![CDATA[half");
        assert_eq!(out.len(), 2);
    }
}

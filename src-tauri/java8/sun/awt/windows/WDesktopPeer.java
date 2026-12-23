package sun.awt.windows;

import java.awt.Desktop;
import java.awt.peer.DesktopPeer;
import java.io.File;
import java.io.IOException;
import java.net.URI;

/**
 * Stands in for Java 8's own class in protected play only. Minecraft 1.12 and
 * older open links through java.awt.Desktop, which asks Windows from inside
 * the game's process and is refused there. Starting rundll32 instead, like
 * newer versions do, lets Peak see the link and open it outside.
 *
 * Rebuild (JDK 8): javac -XDignore.symbol.file -source 1.7 -target 1.7 -g:none WDesktopPeer.java
 */
public class WDesktopPeer implements DesktopPeer {
    @Override
    public boolean isSupported(Desktop.Action action) {
        return true;
    }

    @Override
    public void open(File file) throws IOException {
        shell(file.getAbsolutePath(), "open");
    }

    @Override
    public void edit(File file) throws IOException {
        shell(file.getAbsolutePath(), "edit");
    }

    @Override
    public void print(File file) throws IOException {
        shell(file.getAbsolutePath(), "print");
    }

    @Override
    public void mail(URI uri) throws IOException {
        shell(uri.toString(), "open");
    }

    @Override
    public void browse(URI uri) throws IOException {
        new ProcessBuilder("rundll32", "url.dll,FileProtocolHandler", uri.toString()).start();
    }

    private static void shell(String target, String verb) throws IOException {
        String error = ShellExecute(target, verb);
        if (error != null) {
            throw new IOException("Failed to " + verb + " " + target + ". Error message: " + error);
        }
    }

    private static native String ShellExecute(String target, String verb);
}

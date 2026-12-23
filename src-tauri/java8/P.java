import java.net.URI;

/** Opens links the ways Minecraft does, for the hears_links_from_a_protected_game test. */
public class P {
    public static void main(String[] args) throws Exception {
        for (int i = 0; i < Integer.parseInt(args[1]); i++) {
            String link = "https://example.com/peak?a=1&n=" + i;
            if (args[0].equals("awt")) {
                java.awt.Desktop.getDesktop().browse(new URI(link));
            } else {
                Runtime.getRuntime().exec(new String[] {"rundll32", "url.dll,FileProtocolHandler", link});
            }
            Thread.sleep(50);
        }
        System.out.println("done");
        System.exit(0);
    }
}

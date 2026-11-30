package demo;
import javax.swing.*;
public class Hello {
    public static void main(String[] a) {
        if (a.length > 0 && a[0].equals("--version")) { System.out.println("Bonjour TAMGA 2.4.1 / Java " + System.getProperty("java.version")); return; }
        SwingUtilities.invokeLater(() -> { JFrame f = new JFrame("Bonjour"); f.add(new JLabel("Bonjour TAMGA")); f.pack(); f.setVisible(true); });
    }
}

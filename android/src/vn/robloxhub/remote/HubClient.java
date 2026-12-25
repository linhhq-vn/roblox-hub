package vn.robloxhub.remote;

import java.io.ByteArrayOutputStream;
import java.io.Closeable;
import java.io.IOException;
import java.io.InputStream;
import java.math.BigInteger;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.InterfaceAddress;
import java.net.NetworkInterface;
import java.net.Socket;
import java.security.MessageDigest;
import java.security.cert.CertificateException;
import java.security.cert.X509Certificate;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;

import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLSocket;
import javax.net.ssl.TrustManager;
import javax.net.ssl.X509TrustManager;

/** Nói chuyện với hub (src/link.rs). Java thuần, không phụ thuộc Android. */
public final class HubClient implements Closeable {
    public static final int PORT = 47800;
    public static final int DISCOVERY_PORT = 47801;
    private static final String ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

    private final SSLSocket socket;

    /** Mã hub tính từ chứng chỉ, giống hub_id trong link.rs. */
    public static String hubId(byte[] certificate) throws Exception {
        byte[] hash = MessageDigest.getInstance("SHA-256").digest(certificate);
        BigInteger bits = new BigInteger(1, Arrays.copyOf(hash, 10));
        StringBuilder out = new StringBuilder();
        for (int i = 0; i < 16; i++) {
            if (i > 0 && i % 4 == 0) out.append('-');
            out.append(ALPHABET.charAt(bits.shiftRight(75 - 5 * i).intValue() & 31));
        }
        return out.toString();
    }

    /** "abcd efgh..." người dùng gõ -> dạng XXXX-XXXX-XXXX-XXXX, hoặc null nếu sai. */
    public static String normalizeId(String typed) {
        StringBuilder out = new StringBuilder();
        for (char c : typed.toCharArray()) {
            if (c == '-' || Character.isWhitespace(c)) continue;
            char up = Character.toUpperCase(c);
            if (ALPHABET.indexOf(up) < 0) return null;
            if (out.length() % 5 == 4) out.append('-');
            out.append(up);
        }
        return out.length() == 19 ? out.toString() : null;
    }

    /** Chỉ chấp nhận máy có chứng chỉ khớp mã hub, nên PIN và khóa không tới được máy giả. */
    public HubClient(String host, int port, final String id, int timeoutMs) throws Exception {
        X509TrustManager pinned = new X509TrustManager() {
            public void checkClientTrusted(X509Certificate[] chain, String type) throws CertificateException {
                throw new CertificateException("không dùng");
            }

            public void checkServerTrusted(X509Certificate[] chain, String type) throws CertificateException {
                boolean ok;
                try {
                    ok = chain.length > 0 && hubId(chain[0].getEncoded()).equals(id);
                } catch (Exception e) {
                    throw new CertificateException(e);
                }
                if (!ok) throw new CertificateException("Máy này không đúng mã hub");
            }

            public X509Certificate[] getAcceptedIssuers() {
                return new X509Certificate[0];
            }
        };
        SSLContext context = SSLContext.getInstance("TLS");
        context.init(null, new TrustManager[] {pinned}, null);
        Socket plain = new Socket();
        try {
            plain.connect(new InetSocketAddress(host, port), 4000);
            plain.setSoTimeout(timeoutMs);
            socket = (SSLSocket) context.getSocketFactory().createSocket(plain, host, port, true);
            socket.startHandshake();
        } catch (Exception e) {
            plain.close();
            throw e;
        }
    }

    /** Gửi một dòng JSON, nhận một dòng JSON. */
    public String ask(String line) throws IOException {
        socket.getOutputStream().write((line + "\n").getBytes("UTF-8"));
        socket.getOutputStream().flush();
        InputStream in = socket.getInputStream();
        ByteArrayOutputStream reply = new ByteArrayOutputStream();
        int b;
        while ((b = in.read()) != '\n') {
            if (b < 0 || reply.size() > 200_000) throw new IOException("Hub ngắt kết nối");
            reply.write(b);
        }
        return reply.toString("UTF-8");
    }

    @Override
    public void close() {
        try {
            socket.close();
        } catch (IOException ignored) {
        }
    }

    /** Tìm hub trong mạng LAN. Trả về địa chỉ, hoặc null. Không dùng được qua Tailscale. */
    public static String discover(String id) {
        try (DatagramSocket socket = new DatagramSocket()) {
            socket.setBroadcast(true);
            socket.setSoTimeout(1000);
            byte[] ask = ("RHUB?" + id).getBytes("UTF-8");
            List<InetAddress> targets = new ArrayList<>();
            targets.add(InetAddress.getByName("255.255.255.255"));
            for (NetworkInterface net : Collections.list(NetworkInterface.getNetworkInterfaces())) {
                for (InterfaceAddress address : net.getInterfaceAddresses()) {
                    if (address.getBroadcast() != null) targets.add(address.getBroadcast());
                }
            }
            for (int attempt = 0; attempt < 3; attempt++) {
                for (InetAddress target : targets) {
                    try {
                        socket.send(new DatagramPacket(ask, ask.length, target, DISCOVERY_PORT));
                    } catch (IOException ignored) {
                    }
                }
                DatagramPacket reply = new DatagramPacket(new byte[32], 32);
                try {
                    socket.receive(reply);
                    if (new String(reply.getData(), 0, reply.getLength(), "UTF-8").startsWith("RHUB!")) {
                        return reply.getAddress().getHostAddress();
                    }
                } catch (IOException ignored) {
                }
            }
        } catch (Exception ignored) {
        }
        return null;
    }
}

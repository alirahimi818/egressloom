"""Disposable trust material for the synthetic provider only."""
import subprocess

def certificates(home):
    def openssl(*args):
        subprocess.run(["openssl", *args], cwd=home, check=True, capture_output=True)

    for name in ("trusted", "other"):
        openssl("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
                "-subj", "/CN=" + name, "-addext", "basicConstraints=critical,CA:TRUE",
                "-keyout", name + ".key", "-out", name + ".pem")
    openssl("req", "-new", "-newkey", "rsa:2048", "-nodes", "-subj", "/CN=fixture",
            "-keyout", "leaf.key", "-out", "leaf.csr")
    for name, address in (("valid", "127.0.0.1"), ("mismatch", "127.0.0.2")):
        (home / "extensions").write_text(
            "basicConstraints=critical,CA:FALSE\nextendedKeyUsage=serverAuth\n"
            f"subjectAltName=IP:{address}\n")
        openssl("x509", "-req", "-in", "leaf.csr", "-days", "1", "-CA", "trusted.pem",
                "-CAkey", "trusted.key", "-CAcreateserial", "-extfile", "extensions",
                "-out", name + ".pem")

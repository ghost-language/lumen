"""Releases on this computer, as GitHub has them, for package_test.sh: a folder with files, the version
they are, and the file to write the port into."""

import http.server
import os
import socketserver
import sys

folder, version, port = sys.argv[1:]


class Releases(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        name = os.path.join(folder, os.path.basename(self.path))
        body = b""
        if self.path == "/releases/latest":
            self.send_response(302)
            self.send_header("Location", f"/releases/tag/v{version}")
        elif self.path == "/releases.atom":
            # Where an app that is a beta looks.
            body = f'<link href="http://localhost/releases/tag/v{version}"/>'.encode()
            self.send_response(200)
        elif self.path.startswith("/releases/tag/"):
            self.send_response(200)
        elif os.path.isfile(name):
            with open(name, "rb") as file:
                body = file.read()
            self.send_response(200)
        else:
            self.send_response(404)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


# Not an `HTTPServer`: that one looks up the name of the computer first, which can take a Mac longer
# than anybody waits.
server = socketserver.TCPServer(("127.0.0.1", 0), Releases)
with open(port, "w") as file:
    file.write(str(server.server_address[1]))
server.serve_forever()

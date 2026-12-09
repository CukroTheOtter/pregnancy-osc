"""Which beta releases are now old: called by release.yml once a release is out.

  gh release list --json tagName,isPrerelease --limit 200 | python3 scripts/old-betas.py v0.21.0-beta.2

Prints the tags of the beta releases (pre-releases) older than the given tag,
one per line. A beta of a newer version stays (say, a 0.20.1 fix comes out
while 0.21.0's beta is open). The tags themselves are kept in git: only their
GitHub releases are deleted, so beta numbers are never reused.
"""

import json
import re
import sys

VERSION = re.compile(r"^v(\d+)\.(\d+)\.(\d+)(?:-beta\.(\d+))?$")


def key(tag):
    """(major, minor, patch, beta), a release after all its betas; None if not a version tag."""
    m = VERSION.match(tag)
    if not m:
        return None
    beta = int(m.group(4)) if m.group(4) else float("inf")
    return (int(m.group(1)), int(m.group(2)), int(m.group(3)), beta)


def old_betas(releases, current):
    now = key(current)
    if now is None:
        return []
    return [
        r["tagName"]
        for r in releases
        if r.get("isPrerelease") and r["tagName"] != current and key(r["tagName"]) is not None and key(r["tagName"]) < now
    ]


def test():
    rel = lambda t, pre: {"tagName": t, "isPrerelease": pre}
    listed = [rel("v0.21.0-beta.2", True), rel("v0.21.0-beta.1", True), rel("v0.20.0", False), rel("nightly", True)]
    assert old_betas(listed, "v0.21.0-beta.2") == ["v0.21.0-beta.1"], "a new beta: the older one goes"
    assert old_betas(listed, "v0.21.0") == ["v0.21.0-beta.2", "v0.21.0-beta.1"], "the release: all its betas go"
    assert old_betas(listed, "v0.20.1") == [], "a fix for an older version: the newer beta stays"
    assert old_betas(listed, "oops") == [], "not a version: nothing goes"
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        for tag in old_betas(json.load(sys.stdin), sys.argv[1]):
            print(tag)

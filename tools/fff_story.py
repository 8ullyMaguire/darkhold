#!/usr/bin/env python3
"""Download one story with FanFicFare and emit a Darkhold JSON bundle.

The helper is the only component that touches FFF and EPUB internals. It writes
one JSON object to stdout (or ``--out PATH``). The Rust importer consumes that
object and writes the bodies through the database's own content functions.

Credentials are read from ``DARKHOLD_FFF_USERNAME`` / ``DARKHOLD_FFF_PASSWORD``
and written only to a mode-0600 temporary config; they are never placed in argv
or in the JSON output.
"""
from __future__ import annotations

import argparse
import html
import json
import os
import posixpath
import re
import subprocess
import sys
import tempfile
import zipfile
from datetime import datetime, timezone
from pathlib import Path
from urllib.parse import unquote, urlparse
from xml.etree import ElementTree as ET

from bs4 import BeautifulSoup

CONTAINER_NS = {"c": "urn:oasis:names:tc:opendocument:xmlns:container"}
OPF_NS = {"opf": "http://www.idpf.org/2007/opf"}
DC_NS = {"dc": "http://purl.org/dc/elements/1.1/"}
LOCAL_PREFIXES = (
    ("/home/alvaro/mnt/thinkcentre/media/", "/media/"),
)


def resolve_local_epub(url: str) -> Path | None:
    """Resolve a stored EPUB path without treating an HTTP URL as a file."""
    if url.startswith(("http://", "https://")):
        return None
    raw = url[7:] if url.startswith("file://") else url
    candidates = [Path(unquote(raw))]
    for old, new in LOCAL_PREFIXES:
        if raw.startswith(old):
            candidates.append(Path(new + raw[len(old):]))
    for candidate in candidates:
        if candidate.suffix.lower() == ".epub" and candidate.is_file():
            return candidate
    return None


def epub_metadata(path: Path) -> dict:
    """Read the OPF bibliographic fields, with a filename fallback."""
    title = ""
    author = ""
    description = ""
    subjects: list[str] = []
    language = "en"
    try:
        with zipfile.ZipFile(path) as archive:
            container = ET.fromstring(archive.read("META-INF/container.xml"))
            rootfile = container.find(".//c:rootfile", CONTAINER_NS)
            if rootfile is not None:
                opf = ET.fromstring(archive.read(rootfile.attrib["full-path"]))
                title = (opf.findtext(".//dc:title", default="", namespaces=DC_NS) or "").strip()
                author = (opf.findtext(".//dc:creator", default="", namespaces=DC_NS) or "").strip()
                description = (opf.findtext(".//dc:description", default="", namespaces=DC_NS) or "").strip()
                subjects = [
                    (node.text or "").strip()
                    for node in opf.findall(".//dc:subject", DC_NS)
                    if (node.text or "").strip()
                ]
                language = (opf.findtext(".//dc:language", default="", namespaces=DC_NS) or "en").strip()
    except (KeyError, OSError, ValueError, zipfile.BadZipFile):
        pass
    if not title:
        stem = unquote(path.stem)
        stem = stem.rsplit("-", 1)[0]
        if "_by_" in stem:
            title, author = stem.split("_by_", 1)
            author = author.replace("_", " ")
            title = title.replace("_", " ")
        else:
            title = stem.replace("_", " ")
    return {
        "title": title or path.stem,
        "author": author,
        "description": description,
        "subject_tags": subjects,
        "langcode": language or "en",
        "storyId": unquote(path.stem).rsplit("-", 1)[-1],
        "storyUrl": str(path),
    }



def as_list(value) -> list[str]:
    """Return a clean, case-insensitively de-duplicated list of labels."""
    if value is None:
        return []
    if isinstance(value, (list, tuple)):
        raw = [str(item) for item in value]
    else:
        raw = [str(value)]
    seen: set[str] = set()
    result: list[str] = []
    for item in raw:
        label = " ".join(html.unescape(item).split())
        if not label:
            continue
        key = label.casefold()
        if key in seen:
            continue
        seen.add(key)
        result.append(label)
    return result


def comma_list(value) -> list[str]:
    """Split FanFicFare's comma-joined fields, which are not JSON lists."""
    if value is None:
        return []
    if isinstance(value, (list, tuple)):
        raw: list[str] = []
        for item in value:
            raw.extend(str(item).split(","))
        return as_list(raw)
    return as_list(str(value).split(","))


def plain(value) -> str:
    if value is None:
        return ""
    return BeautifulSoup(html.unescape(str(value)), "html.parser").get_text(" ", strip=True)


def normalize_date(value) -> str | None:
    if not value:
        return None
    text = str(value).strip()
    try:
        parsed = datetime.fromisoformat(text.replace("Z", "+00:00"))
    except ValueError:
        try:
            parsed = datetime.strptime(text, "%Y-%m-%d")
        except ValueError:
            return None
    if parsed.tzinfo is None:
        parsed = parsed.replace(tzinfo=timezone.utc)
    return parsed.astimezone(timezone.utc).replace(microsecond=0).isoformat().replace("+00:00", "Z")


def normalize_status(value) -> str:
    text = str(value or "").casefold()
    if "complete" in text:
        return "complete"
    if "progress" in text or "ongoing" in text:
        return "ongoing"
    if "hiatus" in text:
        return "hiatus"
    if "abandon" in text or "cancel" in text:
        return "cancelled"
    return "unknown"


def story_id(url: str, metadata: dict) -> str:
    for key in ("storyId", "story_id", "id"):
        value = metadata.get(key)
        if value:
            return str(value)
    match = re.search(r"/(?:works|s|story|stories|fiction|series)/([^/?#]+)", url)
    return match.group(1) if match else url


def open_epub(path: Path) -> list[dict]:
    """Read the EPUB spine in order and return ``{title, html}`` chapters."""
    with zipfile.ZipFile(path) as archive:
        container = ET.fromstring(archive.read("META-INF/container.xml"))
        rootfile = container.find(".//c:rootfile", CONTAINER_NS)
        if rootfile is None:
            raise ValueError("EPUB has no META-INF/container.xml rootfile")
        opf_path = rootfile.attrib["full-path"]
        opf = ET.fromstring(archive.read(opf_path))
        base = posixpath.dirname(opf_path)

        manifest: dict[str, str] = {}
        for item in opf.findall(".//opf:manifest/opf:item", OPF_NS):
            manifest[item.attrib["id"]] = unquote(item.attrib["href"])

        spine: list[str] = []
        for ref in opf.findall(".//opf:spine/opf:itemref", OPF_NS):
            href = manifest.get(ref.attrib.get("idref", ""))
            if href:
                spine.append(posixpath.normpath(posixpath.join(base, href)))

        chapters: list[dict] = []
        for href in spine:
            soup = BeautifulSoup(archive.read(href), "html.parser")
            for tag in soup(["script", "style", "nav"]):
                tag.decompose()
            body = soup.body or soup
            text = body.get_text(" ", strip=True)
            if not text:
                continue
            heading = body.find(["h1", "h2", "h3"])
            title = heading.get_text(" ", strip=True) if heading else ""
            if not title:
                title = f"Chapter {len(chapters) + 1}"
            chapters.append({
                "title": title,
                "html": "".join(str(child) for child in body.children),
            })
        return chapters


def write_solver_config(tmp: Path, solver_url: str) -> Path:
    parsed = urlparse(solver_url)
    if not parsed.hostname:
        raise ValueError(f"--solver-url is not a URL: {solver_url!r}")
    path = tmp / "fff-solver.ini"
    path.write_text(
        "\n".join([
            "[defaults]",
            "use_flaresolverr_proxy=true",
            f"flaresolverr_proxy_address={parsed.hostname}",
            f"flaresolverr_proxy_port={parsed.port or 8191}",
            "flaresolverr_proxy_timeout=90000",
        ]) + "\n",
        encoding="utf-8",
    )
    path.chmod(0o600)
    return path


def write_credential_config(tmp: Path, url: str) -> Path | None:
    username = os.environ.get("DARKHOLD_FFF_USERNAME")
    password = os.environ.get("DARKHOLD_FFF_PASSWORD")
    if not username or not password:
        return None
    host = urlparse(url).hostname or ""
    path = tmp / "fff-site.ini"
    path.write_text(
        f"[{host}]\nusername={username}\npassword={password}\n",
        encoding="utf-8",
    )
    path.chmod(0o600)
    return path


def run_fff(
    url: str,
    fff_bin: str,
    solver_url: str | None,
    config_path: str | None,
) -> tuple[Path, dict, list[dict]]:
    local = resolve_local_epub(url)
    if local is not None:
        metadata = epub_metadata(local)
        chapters = open_epub(local)
        if not chapters:
            raise RuntimeError(f"the EPUB contains no readable chapters: {local}")
        metadata.update(metadata_from_intro(chapters[0].get("html", "")))
        if metadata.get("numWords"):
            metadata["numWords"] = metadata["numWords"].replace(",", "")
        return local, metadata, chapters

    with tempfile.TemporaryDirectory(prefix="darkhold-fff-") as td:
        tmp = Path(td)
        command = [
            fff_bin,
            "--non-interactive",
            "--format", "epub",
            "--force",
            "--json-meta-file",
        ]
        config = Path(config_path) if config_path else None
        if config is None and solver_url:
            config = write_solver_config(tmp, solver_url)
        if config:
            command += ["--config", str(config)]
        # A site credential config is separate from the solver config. FFF
        # accepts more than one --config; the later section overrides only its
        # own keys.
        credential_config = write_credential_config(tmp, url)
        if credential_config:
            command += ["--config", str(credential_config)]
        command.append(url)

        result = subprocess.run(
            command,
            cwd=tmp,
            text=True,
            capture_output=True,
            timeout=300,
        )
        if result.returncode != 0:
            tail = (result.stderr or result.stdout or "").strip()[-2000:]
            raise RuntimeError(f"FanFicFare failed ({result.returncode}): {tail}")

        epubs = sorted(tmp.glob("*.epub"), key=lambda p: p.stat().st_size, reverse=True)
        metas = sorted(tmp.glob("*.json"), key=lambda p: p.stat().st_size, reverse=True)
        if not epubs:
            raise RuntimeError("FanFicFare produced no EPUB")
        if not metas:
            raise RuntimeError("FanFicFare produced no JSON metadata")
        metadata = json.loads(metas[0].read_text(encoding="utf-8"))
        chapters = open_epub(epubs[0])
        if not chapters:
            raise RuntimeError("the EPUB contains no readable chapters")
        return epubs[0], metadata, chapters


def strip_title_page(chapters: list[dict], title: str, author: str) -> list[dict]:
    """Drop FanFicFare/FicHub's generated metadata page."""
    if not chapters:
        return chapters
    first = chapters[0]["html"]
    text = plain(first)
    has_marker = "<b>Summary:</b>" in first and "<b>Published:</b>" in first
    has_export_marker = (
        "Exported with the assistance" in text or "Original source:" in text
    )
    has_byline = "<b>By:" in first and "Status:" in text and "Chapters:" in text
    if has_marker or has_export_marker or has_byline:
        return chapters[1:]
    return chapters


def metadata_from_intro(html_text: str) -> dict:
    """Read the source URL and status that FicHub puts on an intro page."""
    result: dict = {}
    if not html_text:
        return result
    soup = BeautifulSoup(html_text, "html.parser")
    for anchor in soup.find_all("a", href=True):
        href = anchor["href"].strip()
        if href.startswith(("http://", "https://")) and "fichub.net" not in href:
            result["storyUrl"] = href
            break
    text = plain(html_text)
    for key, pattern in (
        ("status", r"Status:\s*([^\n]+)"),
        ("datePublished", r"Published:\s*([^\n]+)"),
        ("dateUpdated", r"Updated:\s*([^\n]+)"),
        ("numWords", r"Words:\s*([0-9,]+)"),
    ):
        match = re.search(pattern, text, re.IGNORECASE)
        if match:
            result[key] = match.group(1).strip()
    for bold in soup.find_all("b"):
        label = bold.get_text(" ", strip=True)
        if label.lower().startswith("by:"):
            result["author"] = label[3:].strip()
            break
    if not result.get("author"):
        byline = re.search(r"By:\s*([^\n<]+)", text)
        if byline:
            result["author"] = byline.group(1).strip()
    return result


def count_words(chapters: list[dict]) -> int:
    total = 0
    for chapter in chapters:
        text = BeautifulSoup(chapter["html"], "html.parser").get_text(" ", strip=True)
        total += len(re.findall(r"\S+", text))
    return total


def build_bundle(url: str, metadata: dict, chapters: list[dict]) -> dict:
    title = plain(metadata.get("title")) or "Untitled import"
    author = plain(metadata.get("author"))
    chapters = strip_title_page(chapters, title, author)
    word_count = int(re.sub(r"[^0-9]", "", str(metadata.get("numWords") or "0")) or 0)
    if word_count <= 0:
        word_count = count_words(chapters)
    tag_values: list[str] = []
    for key in ("tags", "subject_tags", "fandoms", "freeformtags", "genre", "category"):
        tag_values.extend(comma_list(metadata.get(key)))
    tags = as_list(tag_values)
    # FanFicFare's subject_tags also carries the work's status and last-update
    # labels; those are not tags.
    tags = [
        tag for tag in tags
        if not tag.casefold().startswith(("last update", "in-progress", "complete", "hiatus"))
    ]
    characters = comma_list(metadata.get("characters"))
    relationships = comma_list(metadata.get("relationships") or metadata.get("ships"))
    return {
        "source_url": metadata.get("storyUrl") or url,
        "story_id": story_id(url, metadata),
        "title": title,
        "author": author,
        "author_url": metadata.get("authorUrl"),
        "summary": plain(metadata.get("description")),
        "language": metadata.get("langcode") or metadata.get("language") or "en",
        "word_count": word_count or None,
        "status": normalize_status(metadata.get("status")),
        "rating": plain(metadata.get("rating")),
        "warnings": comma_list(metadata.get("warnings")),
        "tags": tags,
        "characters": characters,
        "relationships": relationships,
        "published_at": normalize_date(metadata.get("datePublished")),
        "updated_at": normalize_date(metadata.get("dateUpdated")),
        "chapters": chapters,
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--url", required=True)
    parser.add_argument("--fff-bin", default=os.environ.get("DARKHOLD_FFF_BIN", "fanficfare"))
    parser.add_argument("--solver-url", default=os.environ.get("DARKHOLD_FFF_SOLVER_URL"))
    parser.add_argument("--config", default=os.environ.get("DARKHOLD_FFF_CONFIG"))
    parser.add_argument("--out", help="write JSON here instead of stdout")
    args = parser.parse_args()

    try:
        _, metadata, chapters = run_fff(
            args.url, args.fff_bin, args.solver_url, args.config
        )
        bundle = build_bundle(args.url, metadata, chapters)
        encoded = json.dumps(bundle, ensure_ascii=False)
        if args.out:
            Path(args.out).write_text(encoded, encoding="utf-8")
        else:
            sys.stdout.write(encoded)
        return 0
    except Exception as error:  # noqa: BLE001 - the CLI needs one actionable line
        sys.stderr.write(f"fff_story: {error}\n")
        return 2


if __name__ == "__main__":
    raise SystemExit(main())

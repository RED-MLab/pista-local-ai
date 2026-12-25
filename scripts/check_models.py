#!/usr/bin/env python3
"""Compares assets/models.json with Ollama's library.

Every name must exist, and every size must be right. Used by .github/workflows/check.yml.
More names can be given to see how big they are: scripts/check_models.py gemma3:270m
"""

import json
import pathlib
import sys
import urllib.error
import urllib.request

LIST = pathlib.Path(__file__).parent.parent / "assets/models.json"


def size(name: str) -> float:
    """The size of a model in GB, as Ollama downloads it."""
    model, tag = name.split(":")
    url = f"https://registry.ollama.ai/v2/library/{model}/manifests/{tag}"
    kind = "application/vnd.docker.distribution.manifest.v2+json"
    request = urllib.request.Request(url, headers={"Accept": kind})
    with urllib.request.urlopen(request, timeout=30) as answer:
        return sum(layer["size"] for layer in json.load(answer)["layers"]) / 1e9


def main() -> int:
    wrong = 0
    listed = {
        choice["tag"]: choice["download_gb"]
        for family in json.loads(LIST.read_text())
        for one in family["sizes"]
        for choice in one["options"]
    }
    for name in [*listed, *sys.argv[1:]]:
        try:
            real = size(name)
        except urllib.error.HTTPError as error:
            print(f"MISSING  {name}: {error}")
            wrong += name in listed
            continue
        expected = listed.get(name)
        if expected is None:
            print(f"new      {name}: {real:.3g} GB")
        elif abs(real - expected) > max(0.05 * real, 0.06):
            print(f"WRONG    {name}: listed as {expected} GB, but it has {real:.3g} GB")
            wrong += 1
        else:
            print(f"ok       {name}: {real:.3g} GB")
    print(f"{len(listed)} models, {wrong} wrong")
    return min(wrong, 1)


if __name__ == "__main__":
    sys.exit(main())

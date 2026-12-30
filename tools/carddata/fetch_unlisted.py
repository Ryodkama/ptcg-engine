#!/usr/bin/env python3
"""ptcg-ai-toolkit の索引に無いカードを、公式の詳細ページから取る。

索引は公式のカード検索の画像の場所から作られていて、画像が別の場所（legend）にある BREAK進化ポケモンと、画像の無い
カードが抜けている（#331）。エクストラで使えるのに索引に無いカードを取り、索引と同じ形のファイルを書く。
carddata の `--add` で足す。

  python3 -I tools/carddata/fetch_unlisted.py <ptcg-ai-toolkit のディレクトリ> <出力のディレクトリ>

出力のディレクトリにもうあるカードは、取り直さない。出力は公式のカードデータなので、コミットしない（`data/` の下に書く）。
"""

import importlib.util
import json
import os
import re
import sys
import time

HEADING_RE = re.compile(r"<h1[^>]*>(.*?)</h1>", re.S)
SYMBOL_RE = re.compile(r'class="img-regulation" alt="([^"]+)"')
IMAGE_RE = re.compile(r"/card_images/[^\"']*/(\d{6}_[A-Z]_[^\"'/]+)")
# 画像ファイル名の、カードの種類の文字
KINDS = {"ポケモン": "P", "トレーナーズ": "T"}
# 公式ページを取る間隔（秒）
WAIT = 2.0


def load_parser(toolkit):
    path = os.path.join(toolkit, "scripts", "fetch_card_texts.py")
    spec = importlib.util.spec_from_file_location("fetch_card_texts", path)
    parser = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(parser)
    parser.UA = "Mozilla/5.0"
    return parser


def read_json(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def read_done(out, name):
    """前に取ったもの。JSON の番号は文字列なので、数にもどす。"""
    path = os.path.join(out, name)
    if not os.path.exists(path):
        return {}
    return {int(card_id): value for card_id, value in read_json(path)["cards"].items()}


def main(toolkit, out):
    parser = load_parser(toolkit)
    index = read_json(os.path.join(toolkit, "data", "pkhof-cards.json"))
    extra = read_json(os.path.join(toolkit, "data", "regulations.json"))["extra"]
    listed = {card[0] for card in index["cards"]}
    os.makedirs(out, exist_ok=True)
    cards, det = [], {}
    done = os.path.join(out, "pkhof-cards.json")
    if os.path.exists(done):
        before = read_json(done)
        cards = before["cards"]
        det = {int(card_id): value for card_id, value in before["det"].items()}
    texts = read_done(out, "card-texts.json")
    evolutions = read_done(out, "evolutions.json")
    missing = sorted(set(extra) - listed - {card[0] for card in cards})
    for card_id in missing:
        page = parser.fetch(card_id)
        heading, symbol = HEADING_RE.search(page), SYMBOL_RE.search(page)
        text = parser.parse(page)
        if not (heading and symbol and text):
            sys.exit(f"{card_id}: ページを読めない")
        detail = parser.parse_det(page)
        is_pokemon = detail[2] > 0
        image = IMAGE_RE.search(page)
        kind = KINDS["ポケモン" if is_pokemon else "トレーナーズ"]
        file = image.group(1) if image else f"{card_id:06}_{kind}_NOIMAGE"
        cards.append([card_id, parser.clean_name(heading.group(1)), symbol.group(1), file])
        texts[card_id] = text
        if is_pokemon:
            det[card_id] = detail
            evolution = parser.parse_evolution(parser.evolution_section(page))
            if evolution:
                evolutions[card_id] = evolution
        time.sleep(WAIT)
    cards.sort()
    version = read_json(os.path.join(toolkit, "data", "evolutions.json"))["v"]
    for name, value in (
        ("pkhof-cards.json", {"cards": cards, "det": det}),
        ("card-texts.json", {"cards": texts}),
        ("evolutions.json", {"v": version, "cards": evolutions}),
    ):
        parser.write_json(os.path.join(out, name), value)
    print(f"{len(missing)} 枚を取り、合わせて {len(cards)} 枚を {out} に書いた")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(*sys.argv[1:])

# Docs＋Pages設計：最近の変更の反映と初心者向けGUIの冒頭化

- 日付: 2026-12-08
- 前提: `docs/superpowers/specs/2026-12-08-docs-generation-design.md` を本書で上書きする。新規 `md_to_site.py` は作らない
- 対象の変更: #54 config CLI / #55 web EOL 宣言 / #56 export CLI / #58 GUI SQL パネル（Tauri）。#57 rules 整理＋tripwire は利用者向け動作に影響しないため対象外とし、記録のみ残す
- 方式: 単一スライス一括（人間正本→生成器拡張→再生成→golden を 1 PR で）。PBI-18 とは独立。#58 は merge 済みのため依存なし
- 決定事項（brainstorming）: 範囲＝正本＋Pages＋生成化／web＝EOL 宣言＋GUI 誘導／日本語＝4 点とも自然な日本語に／生成＝`pages-build.py` 拡張／GUI＝初心者向けに厚く・冒頭配置・スクショ付き

## 背景

`site/` は `pages.yml` が main push 時にそのまま配信する。正本（README en/ja、`docs/specs/*.md`、CHANGELOG）に #54・#56・#58 が未反映で、`site/` の web 節は「開発中」のまま、`gui.html` 自体が存在しない。web は作らない方針（EOL）で、力を入れたのは Tauri の OS ネイティブ GUI のため、初心者が最初に触る面として冒頭に置く。

## スコープ

- 人間向け正本
  - `README.md`・`README.ja.md`: Install 直後に「GUI ではじめる」節を新設。`config`（`--set KEY=VALUE`）・`export`（redacted バンドル）の節を `sql` 節の後に追加。GUI 節に SQL Explorer の 1 段落を足す
  - `docs/specs/cli.md`: `## config`・`## export` を `--help` と突き合わせ、`## web` に EOL 注記を足す。`web --help` の「In development」文言はコード側も EOL に寄せる
  - `docs/specs/gui.md`: SQL パネル IPC（`DEFAULT_SQL_LIMIT`・`MAX_SQL_LIMIT`・`SQL_QUERY_TIMEOUT` による読取専用実行）を追記し、「SQL explorer は web-only」の記述を改める。Single Source of Truth の三者記述から web を外す
  - `CHANGELOG.md` Unreleased `Added`: `config`・`export`・GUI SQL Explorer の 3 行。web EOL は既存の `Deprecated` を残す
- Pages
  - `site/index.html`・`index_ja.html`: マストヘッド直後に「GUI ではじめる」（スクショ＋3 手順）。web 節は EOL＋GUI 誘導に書換え、パイプライン表に `config`・`export` 行を追加
  - `site/docs.html`・`docs_ja.html`: 同型の EOL 書換えと `config`・`export` 行の追加、spec map に `gui` を追加
  - `site/specs/gui.html` を新設し、`site/specs.html` から導線を張る。`site/cli.html` はバイナリから再生成
- 対象外: #57 の Pages 化、`gui.md`・`web.md` 以外の specs の生成化、全 specs の一括生成化

## アーキテクチャとコンポーネント

既存 `scripts/pages-build.py`（stdlib のみ）を拡張する。新規ファイルは作らない。手書き CSS・レイアウトは維持し、生成器は本文ブロックのみ変換する。

- 入力→出力: `README.md`→`site/index.html`、`README.ja.md`→`index_ja.html`、`docs/specs/cli.md`→`site/specs/cli.html`、`docs/specs/gui.md`→`site/specs/gui.html`
- `SPEC_FILES` に `gui.md` を追加する。`README→index` ビルダーは `page_shell` と `md_to_html` を再利用し、`page_shell` の実シグネチャに合わせて呼ぶ
- 対応記法: 見出し・段落・リスト・コードブロック・表・相対リンク・画像のみ。それ以外は素通し＋警告ログ。フル Markdown には対応しない
- スクショ: 実起動画面を `site/assets/gui-doctor.png`（en、最小 1 枚。ja があれば 2 枚まで）として同梱し、README と Pages の双方から相対参照する。生成器は画像を素通しし、参照先の欠落はリンク切れとして扱う

## データフロー

- 変換単位は md 1 ファイル→対応 html 1 ファイル。各 html の既存ヘッダ・フッタを流用し、本文ブロックだけを置換する。置換位置は実装時に対象ファイルの実構造を見て定め、目印コメントがなければ追加する
- md 内の相対リンクは対応する html へ書換える。生成物のリンク・アセットはすべて相対（`./`）に正規化する（`/saniwalens` base 配下対応）。`grep -r 'href="/' site/` で検証する
- 既存 html と再生成 html の本文を正規化比較し、想定外の差分が出たら fail とする。初回は手書き→生成の切替差分をレビューして bless する
- スクショは生成対象外の静的資産とし、`pages-build.py` の再実行で変更されないこと

## 日本語方針（yomiyasu）

- 対象: `README.ja.md`・`index_ja.html`・`docs_ja.html`・CHANGELOG 新規行。補助動詞と形式名詞の「事」「為」はひらがなにする。原文にない動作主・条件・数値は足さない
- 初心者手順は動作主を明確にする（利用者が押す／アプリが開く）。断定の強さは変えず、勧め・決まり・説明の文末を使い分ける。表記ゆれ（長音・送り仮名）は原文のまま残す

## エラー処理

- 未対応記法: 黙って落とさず stderr に `WARN <file>:<line>` を出し、原文を `<pre>` で素通しする。CI（`--strict`）では WARN をエラー化する
- リンク切れ（md 内リンク・画像参照の解決先が存在しない場合）は fail とする
- 冪等性: 同入力→同出力（時刻・絶対パスを埋め込まない）。再実行で差分が出たらバグとして扱う

## テスト

- Golden: `tests/site_pages.rs` に fixture md→html の round-trip を pin する（hermetic、inline fixture）。初回は生成物をレビューして bless し、以降の差分は red とする
- DoD: 人間正本の更新＋4〜5 ページ再生成＋目視差分レビュー済み、golden green、`grep href="/"` clean、実起動スクショの同梱、初心者が Release から起動して doctor を見るまでの手順が en/ja ともに途切れないこと、全 suite green

## Amendment 2026-12-08（B 方向）

- 最終レビューの人間判断は B: README 生成方向を bless し、shell 復元はしない
- 本書の「各 html の既存ヘッダ・フッタを流用し、本文ブロックだけを置換」は
  `index.html` / `index_ja.html` について本 Amendment で上書きする。
  `index` は README ダンプで正とする（masthead・install カード等の
  手書き shell は復元対象外）。`build_index` が `page_shell`＋`md_to_html`
  で全ページを生成し、タイトル／説明文は `INDEX_META` に固定する
  （README h1・冒頭段落からの自動導出は placeholder を生むため使わない）
- 範囲の補足: `site/docs.html`・`docs_ja.html` は生成対象外の手書きのまま
  とし、web EOL＋GUI 誘導への書換え・パイプライン表 `config`・`export` 行の
  追加・spec map への `gui` 追加は人手で同型に反映する

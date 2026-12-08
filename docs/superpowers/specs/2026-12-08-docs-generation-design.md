# Docs 同期設計: 最近の変更の Pages＋人間向け文書への反映と md→html 生成化

- 日付: 2026-12-08
- 対象の変更: #54 config CLI / #55 web EOL 宣言 / #56 export CLI / #57 audit（rules 整理＋tripwire）/ #58 gui-sql（Tauri SQL パネル）
- 方式: 単一スライス（人間 docs 更新＋最小 generator＋対象ページ再生成を 1 PBI・1 PR で）

## 背景

`site/` は手書き HTML（ビルドなし）で `pages.yml` が main push 時にそのまま配信する。
正本（README en/ja、`docs/specs/*.md`、CHANGELOG）に #54〜#58 が未反映で、
手書き HTML との二重管理が乖離を再発させる。今回の更新と同時に最小の生成化を行い、
乖離を機械的に防ぐ。

## スコープ

- 人間向け正本: `README.md`・`README.ja.md`（config・export・GUI SQL の追記）、
  `docs/specs/cli.md`（config・export 契約）、`docs/specs/gui.md`（SQL パネル＋web EOL 注記）、
  `CHANGELOG.md` Unreleased（#54/#56/#58・rules 整理の記録）
- Pages: `site/index.html`・`index_ja.html`・`site/specs/cli.html`・`site/specs/gui.html` を再生成
- 依存: #58 merge 後に着手（GUI 記述の正本が定まるため）。PBI-18 とは独立
- 対象外: 上記以外の specs html、audit 系文書の Pages 化

## アーキテクチャとコンポーネント

既存 `scripts/` に `md_to_site.py`（stdlib のみ、依存追加なし）を置く。
手書き CSS/レイアウトは維持し、generator は本文ブロックのみ変換する。

- 入力→出力の対応: `README.md`→`site/index.html`、`README.ja.md`→`index_ja.html`、
  `docs/specs/cli.md`→`site/specs/cli.html`、`gui.md`→`gui.html`
- 対応記法: 見出し・段落・リスト・コードブロック・表・相対リンク・画像のみ。
  それ以外（生 HTML ブロック等）は素通し＋警告ログ
- YAGNI: フル Markdown には対応しない。実際に使う記法だけをサポートする

## データフロー

- 変換単位は md 1ファイル→対応 html 1ファイル。各 html の既存ヘッダ/フッタを流用し、
  本文ブロックだけを置換する（レイアウト崩れ防止）。置換位置の特定方法は実装時に
  対象4ファイルの実構造を見て定める（目印コメントがなければ追加する）
- md 内の相対リンク（`./cli.md`、`../README.md` 等）は対応する `./cli.html` へ書き換える
- 生成物のリンク・アセットはすべて相対（`./`）に正規化する（`/saniwalens` base 配下対応）。
  `grep -r 'href="/' site/` で検証する
- 既存 html と再生成 html の本文を正規化比較し、想定外の差分が出たら fail。
  初回は手書き→生成の切替差分をレビューして bless する

## エラー処理

- 未対応記法: 黙って落とさず stderr に `WARN <file>:<line>` を出し、原文を `<pre>` で素通しする。
  CI（`--strict`）では WARN をエラー化する
- リンク切れ: md 内リンクの解決先が存在しない場合は fail（dangling 参照の機械検出）
- 冪等性: 同入力→同出力（時刻・絶対パスを埋め込まない）。再実行で差分が出たらバグとして扱う

## テスト

- Golden: 今回更新する4ページ分の入出力ペア（md→html）を `tests/site/` golden として pin。
  初回は生成物をレビューして bless、以降の差分は red
- 統合テスト1件: `cargo test` から generator を呼ぶ小さな fixture md→html の round-trip
- DoD: 4ページ再生成＋目視差分レビュー済み、golden green、`grep href="/"` clean、全 suite green

## 将来の拡張（今回やらない）

- 全 specs html の生成化（今回の4ページで検証してから判断）
- `site/` のプレビュー用ローカルサーバ手順（必要になれば）

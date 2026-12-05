# Design: web UI の廃止（CLI 集約＋ GUI 移植、EOL 宣言先行）

- 状態: 承認済み（2026-12-05、brainstorming セクション 1–4）
- 背景: ネイティブ GUI（Tauri）が読み取り 10 ビュー＋chart＋root picker に
  到達し、第一表面になりつつある。実装の注力を CUI と GUI に寄せるため、
  web UI（`saniwalens web`）を廃止する。方式は CLI 集約＋ strangler（案 C）。

## 1. アーキテクチャ

- 書き込み・実行系の正本は CLI サブコマンドとし、スクリプト可能性を保証
  する（args/stdin＋exit code＋`--format json`）。既存の正本は Sql
  （stdin 対応済み）・Optimize `--apply`・Cleanup。そのまま残す。
- 不足分（config 書き換え・export redaction バンドル・briefing 編集）は
  CLI サブコマンドとして新設する。新規ロジックは lib に置き、CLI と
  GUI の IPC が共有する（Slice 1–3a の seam 流儀の拡張）。ロジック複製禁止。
- 読み取り系の契約は CLI＋GUI に縮む。三者一致（CLI `--format json`／
  web `/api/views/*`／GUI IPC の同一 Serialize ペイロード）から web を外し、
  Single Source of Truth 条項を二者に書き換える。
- web EOL 宣言を先行する。README 両言語・`docs/specs/web.md`・CHANGELOG
  に宣言を入れ、その日から web は機能追加停止（致命的不具合のみ修正可、
  原則触らない）。

## 2. 構成要素と順序

1. **EOL 宣言 PBI（最初）**: 上記 3 ファイルへの宣言＋凍結規則の明文化。
2. **CLI 充足 PBI 群（C の中核）**: 不足コマンドの新設を 1 コマンド 1PBI の
   縦スライスで。各 PBI の DoD に「web の同等経路と入出力一致のテスト」を
   含め、web が正本参照になる逆転を防ぐ。
3. **GUI 移植 PBI 群**: 既存 PBI 05（optimize＋cleanup）を先頭に、
   SQL 実行→export→config 編集→guide/briefing 編集の順。各移植 PBI の
   完了条件に「対応する web 経路の削除」を含める（strangler の片肺化）。
4. **終末 PBI（最後）**: `saniwalens web` サブコマンド・`src/web/`・資産・
   e2e・`web.md` の一掃と終了宣言。DoD に「残骸 grep ゼロ＋全ゲート緑」。

移植順の根拠は価値順（optimize が不満の本体、PBI 05 起票済み）＋依存順
（CLI 充足が GUI 移植の前提）。

## 3. テスト・spec・ゲートの移管

- **e2e（Playwright）**: 機能ごとに GUI スモーク or CLI テストへ移管し、
  移管済みから削除する。移管先がない検査（ブラウザ固有）は削除理由を
  PBI に記録して落とす。終末 PBI で `e2e/` の web 依存をゼロにする
 （`e2e-gui.sh` は存続）。
- **web-check・CP932 web 系**: web 資産が消える PBI で対応ゲートを同時削除
  する。`web-check.mjs` 自体は温存せず、web 対象が無くなった時点で
  スクリプトごと削除する（空ゲートの温存禁止）。
- **spec**: `docs/specs/web.md` は EOL 宣言後は更新停止→終末 PBI で
  `archived/` へ移動する（削除ではなくアーカイブ）。`cli.md` に新設
  コマンドの契約を追記し、`gui.md` は移植完了ごとに同期する。
- **CI**: web 由来ジョブは終末 PBI で削除する。strangler 期間は
  「落ちたら直す、増やさない」。

## 4. 成功基準・範囲外・リスク

- 成功基準: (1) `saniwalens web` が存在しない（`--help` に出ない）。
  (2) `src/web/`・web 資産・web 由来 e2e・web-check が存在しない。
  (3) web にしかなかった全書き込み系が CLI からスクリプト可能。
  (4) 同じ操作が GUI からもできる。(5) 全ゲート緑＋`web.md` は archived へ。
- 範囲外: ストア形式・transcript 収集経路の変更、移植と同等以上の GUI 新機能
  （別 PBI）、`Tui` ガイドの扱い変更（残す）。
- リスクと対策: (a) 移植中の web 不具合→凍結規則どおり致命的のみ修正し、
  回避策は CLI で案内する。(b) CLI 新設コマンドの命名衝突→既存 `Command`
  列挙の語彙に合わせ、spec 先行とする。(c) strangler 期間の二重表面→
  EOL 宣言で期待値を明示し、README に常時「web は廃止予定」の帯を置く。

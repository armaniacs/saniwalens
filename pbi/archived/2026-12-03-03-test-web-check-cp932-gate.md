# PBI: web-check に i18n 値の CP932 ラウンドトリップ自動ゲートを追加

## ユーザーストーリー

web UI の文言を書く開発者として、`i18n.js` の全 ja 値が CP932 で
表現可能かを `npm run web-check` が自動検査してほしい。なぜなら、
現状は手動確認のみで、PBI の証拠行に「この文字種の自動ゲートは無い」
と正直に書く状態が続いているから（PBI 2026-12-03-01 の実績）。

## 優先度

- 順位: 03 / 全候補数 4
- RICE スコア: 2.4（Reach=3 / Impact=1 / Confidence=80% / Effort=1）
- 根拠: UI 文言を触るすべての今後の PBI で手動確認が発生し続ける
  繰り返しコストを止める。Confidence が 80% なのは、依存ゼロでの
  CP932 エンコード検査の実現方式に設計判断が残るため

## 背景

- 発生源: PBI 2026-12-03-01（archived）のブランチ全体レビュー裁定
  「CP932 自動ゲートは follow-up PBI。ツール作業は独立スライスで」
- 現状: `npm run web-check` は i18n en/ja のキー対称性（dead-key gate）は
  見るが、値の文字種は見ない（e2e/scripts/web-check.mjs）
- 制約: e2e/package.json の依存は playwright のみ。新規依存は追加しない

## 設計上の論点（実装者の判断を残す場所）

Node の `TextEncoder` は UTF-8 専語で、CP932 へのエンコードは標準では
できない（`TextDecoder('shift_jis')` はデコード専用）。依存ゼロで
検査する方式の候補:

1. WHATWG encoding index（cp932）から生成した縮小テーブルを
   e2e/scripts/ に同梱し、文字ごとにエンコード可否を逆引きする
2. 生成スクリプトで許容文字集合を作り、集合外を違反とする方式

どちらを採るかは実装者が決めてよい。固定する要件は次の 3 点のみ:

- 新規 npm 依存を追加しない
- 違反時に、違反文字とキー名を列挙して失敗する（最初の 1 件で止めない）
- 誤検出（実際は CP932 で表現可能な文字を違反とする）が起きたら、
  テーブル生成の誤りとして修正する（例外の場当たり追加をしない）

## BDD受け入れシナリオ

```gherkin
Scenario: 範囲外文字が入ったらゲートが落とす
  Given i18n.js の ja 値の 1 つに CP932 外の文字（例: U+2014 の em dash）
    が入っている
  When npm run web-check を実行する
  Then web-check は失敗し、違反文字とそのキー名が表示される

Scenario: 現行の辞書はグリーンである
  Given i18n.js の全 ja 値が現状のまま保たれている
  When npm run web-check を実行する
  Then ゲートは通る（既存の dead-key gate と併存する）

Scenario: en 側は ja ゲートの対象外である
  Given en 値に ASCII 外の文字が入っている
  When npm run web-check を実行する
  Then ja ゲートは en 値を検査しない（en の扱いは実装者が報告に明記）
```

## 受け入れ基準

- [x] `npm run web-check` が ja 値の CP932 表現可能性を検査する
  証拠: bc0c429、web-check.mjs に cp932 テストを登録
- [x] 違反時の失敗出力に、キー名と違反文字（コードポイント付き）が
      全件列挙される
  証拠: RED #2 で実辞書 8 行（キー + 文字 + コードポイント）を列挙、
  列挙は cp932.test.mjs の pin で常設
- [x] 現行の i18n.js でグリーン
  証拠: 文言置換 8 か所（`·`→`・` x6、`〜`→`～`、`✓`→`完`）と同時着地、
  web-check 54 tests / 0 fail
- [x] 新規 npm 依存ゼロ
  証拠: e2e/package.json は差分なし（レビュー確認）
- [x] ゲート自身のテスト（純関数として切り出し、
      briefing-diff.test.mjs の前例に倣う）で、違反検出と通過の両方向を
      覆う
  証拠: cp932.test.mjs 9 件（検出・列挙・重複圧縮・半角カナ境界・
  代表記号・astral・テーブルソート済み・実辞書クリーン）

## テスト戦略

- 単体（node test runner、e2e/scripts/*.test.mjs の前例）:
  検査関数への違反文字入力で違反リストを返すこと、許容文字で空を返す
  こと。境界（半角カナ、機種依存記号の代表値）を含む
- 統合: web-check 実行が新しい検査を組み込んでいること
  （意図的に違反させた一時辞書で失敗する e2e 内確認）

## 実装者向け注記

- 縮小テーブル方式の場合、テーブルの生成スクリプトも同梱し、
  再生成手順をスクリプト先頭のコメントに書くこと
  （手作業メンテのテーブルを残さない）
- `web-check.mjs` の既存構成（readdirSync による自動発見、test.mjs
  登録）に従う。新規ファイルは既存の命名に揃える
- この PBI は src/web/assets/ を触らない。触ることになった場合、
  embedded-assets 規約のフル cargo test が発火する点に注意

## 見積もり

3（テーブル生成方式の設計判断を含む）

## Definition of Done

- [x] 全 BDD シナリオが自動テストとして実装されパスする
  証拠: シナリオ 1 は RED #2 の実出力、2 は web-check 54/0、
  3 は en 値が差分なし（レビュー確認）
- [x] web-check の全項目（既存 + 新規）がグリーン
  証拠: 54 tests / 0 fail。i18n.js 触りのためフル cargo test も
  1500 passed（46 suites）
- [x] コードレビュー完了
  証拠: タスクレビュー Approved（生成テーブルの独立再現検証で
  4249 レンジが完全一致）+ ラウンド全体レビュー Ship-ready。
  Important 1（関数ローカル ja 文字列が gate 外）は後続 PBI
  2026-12-03-06 に分離済み
- [x] PBI 2026-12-03-01 で手動だった CP932 確認の証拠行に、
      「以降は web-check が担保」の追記先がアーカイブ側で確認できる
      （アーカイブ済み PBI の書き換えではなく、本 PBI の報告での確認でよい）
  証拠: 本報告（pbi03-report.md PART 2）をもって確認。
  対象外の関数ローカル文字列は PBI 06 で拡張する

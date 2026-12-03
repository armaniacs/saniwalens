# PBI: CP932 ゲートの ja 網羅を関数ローカル文字列まで広げる

## ユーザーストーリー

web 文言を書く開発者として、`i18n.js` 内の関数ローカルな ja 文字列
（`localizeWedge` の `jaMap`、load-mode ラベル、surface-kind ラベル、
friction-suggestion の `jaMap`）も CP932 ゲートの検査対象になっていて
ほしい。なぜなら、現状そこに U+2014 などを入れても `npm run web-check`
が緑のままのため、PBI 2026-12-03-03 のゲートが「全 ja 値」を担保して
いることにならないから。

## 優先度

- 順位: 06 / 台帳 2026-12-03-00 の 6 件目
- RICE スコア: 2.0（Reach=2 / Impact=0.5 / Confidence=100% / Effort=0.5）
- 根拠: 03 のレビューで Important 判定になった網羅の穴。今日の文字列は
  検証済みでクリーンだが、ゲートの価値（違反の自動検出）は穴があると
  半減する。03 の制約（assets 再構成禁止）と衝突したため本 PBI に分離

## 背景

- 発生源: PBI 2026-12-03-03（bc0c429）のタスクレビュー Important 1。
  ゲートの walk は `DICTIONARIES.ja` + `GLOSSARY` の ja term/body のみ。
  関数ローカルの ja マップ（`i18n.js` の `localizeWedge` ~L1339、
  load-mode ラベル ~L1370、surface-kind ラベル ~L1395、
  friction-suggestion ~L1425）は対象外で、行番号は 03 着地時点の目安
- 付帯（03 レビューの Minor を搬入）:
  - チェッカーが非文字列値を黙って skip する（`cp932-check.mjs` ~L4291）。
    将来ネストした ja 値が入ってもカバレッジ外逸にシグナルがない
  - web-check レベルの失敗経路を再現する常設フィクスチャがない
    （RED #2 は実辞書で 1 回きり。配線の検証が構造的のみ）
  - 新規 .mjs ファイルのコメントに em dash 6 行
    （`cp932-check.mjs:8,22,4283`、`cp932-generate.mjs:6`、
    `cp932.test.mjs:5,7`。規約の対象外だが、CP932 を司るファイルとして
    U+2015 か言い換えに寄せる）

## BDD受け入れシナリオ

```gherkin
Scenario: 関数ローカル ja 文字列の違反がゲートに落ちる
  Given i18n.js の関数ローカル ja マップの 1 つに U+2014 を含むテスト用
    文字列がある（フィクスチャとして）
  When npm run web-check を実行する
  Then web-check は失敗し、そのキーと文字が列挙される

Scenario: 辞書はグリーンを維持する
  Given 現行の i18n.js がそのまま保たれている
  When npm run web-check を実行する
  Then ゲートは通る

Scenario: 非文字列値は黙って無視されない
  Given チェッカーの walk 対象に文字列でない値が現れる
  When 検査が進む
  Then その旨がシグナル（警告または失敗）になり、カバレッジ外逸が
    隠れない
```

## 受け入れ基準

- [x] ゲートの walk が i18n.js の全 ja 表示文字列を網羅する。
      網羅の機械的証拠（ja 文字列の全ソース位置の列挙と walk 対象の
      対照表）を報告に残す
  証拠: 対照表 8 ソース/593 文字列（pbi06-report.md、行番号ズレ 1 行は
  修正済み）。レビュアーが jaDisplayEntries を実辞書で独立再実行
  （ファミリー別計数が完全一致）+ i18n.js の CJK 行スキャンで
  全走査位置が 8 ファミリーのいずれかに写像されることを確認
- [x] 実現方式（マップの export、DICTIONARIES/GLOSSARY への集約、
      登録レジストリ等）は実装者が決め、零ビルド規約と
      assets 構成の最小変更で行う
  証拠: 関数ローカル ja マップ 4 種をモジュールレベル export 6 本へ
  hoist（en 側は変更なし・ゲート対象外を維持）。i18n.js のみ assets 触り、
  新規依存なし（レビュー確認）
- [x] 非文字列値への遭遇がシグナルになる
  証拠: {key, nonString} の失敗行（key で重複排除）。
  ソース消失は 8 個の undefined シグナル = カバレッジ縮小は失敗する
  （cp932.test.mjs:179-197）
- [x] web-check レベルの失敗経路を常設テストで pin する
  証拠: cp932-fixture.test.mjs が web-check testFiles に登録済み。
  植えた U+2014 を旧 walk が素通し・新 walk が key+文字を列挙する
  ことを deepEqual で assert（レビュアーが新旧差分を再現）
- [x] .mjs コメントの em dash 6 行を解消
  証拠: 変更 .mjs 6 ファイルの U+2014 スキャン = コメント 0 件
  （残存はテストが assert 対象として植えた文字列データのみ）
- [x] 新規 npm 依存ゼロ。assets を触るためフル cargo test をコミット前に
      1 回
  証拠: package.json 無変更。cargo 1504（46 suites）を asset 変更後と
  doc 編集後の 2 回実行

## テスト戦略

- 単体（cp932.test.mjs の追加分）: 非文字列値のシグナル、
  関数ローカル マップの walk 組み込み
- web-check 統合: 一時辞書フィクスチャで失敗経路を pin
- フル cargo test（assets 触り）

## 実装者向け注記

- 03 の生成テーブル（`cp932-check.mjs`）と generator はそのまま使う。
  テーブルの再生成は不要なはず（walk の拡張のみ）。触れたら
  再生成コマンドで差分ゼロを確認すること
- マップの集約方式を取る場合、en 側の対応するマップの扱いも
  一貫させること（en は gate 対象外という現行の判断を壊さない）
- 行番号は目安。着手時に再確認すること

## 見積もり

2（walk 拡張 + シグナル + フィクスチャ。集約方式の選択を含む）

## Definition of Done

- [x] 全 BDD シナリオが自動テストとして実装されパスする
  証拠: cp932 15/15（旧 9 + 新規 6: 非文字列シグナル、walk 組み込み、
  en 除外、ソース消失シグナル等）+ cp932-fixture 1 + web-check 61/61
- [x] web-check 全項目 + フル cargo test がグリーン
  証拠: web-check 61/61（cp932 + cp932 fixture を含む一覧が結果 banner
  に反映）/ cargo 1504（46 suites）×2
- [x] コードレビュー完了
  証拠: タスクレビュー spec 準拠・Approved（Critical/Important なし、
  Minor 4 件は記録または修正済み）。ラウンド全体レビュー Ship-ready 相当
  （e2e/README.md の系列一覧追記のみ fix-before-merge、5266327 で解消）
- [x] PBI 2026-12-03-03 のレビュー Important 1 が解消したことを
      報告が示す
  証拠: 関数ローカル ja マップ 4 種がすべて walk 対象入り
  （対照表 + レビュアーの独立検証）。PBI 03 Important 1 解消

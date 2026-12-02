# 対応範囲

IDWには別途[保存2D要素の実験表示](drawing.ja.md)があります。図面意味・物理単位・native描画精度を適格化した対応ではありません。

[English](support.md) | 日本語

`inventor_kit.capabilities()` は [機械可読な対応表](../python/inventor_kit/capabilities.json) を返します。
この表は形式の対応範囲を宣言し、実行ホストや各 OS の CI 成功を証明するものではありません。

| 対象 | 確認済みの範囲 | 未対応・未検証 |
| --- | --- | --- |
| IPT / IAM / IDW / IPN | CFB、上限付き OLE プロパティ、限定サムネイル | 図面、フィーチャ、PMI の意味解析 |
| IPT 保存形状 | RSeDb schema 31、Meta 8、PmBRep major 19 / 20 / 23 / 25 / 26 / 28 / 30 / 31 の検証済み構造。候補: major 21 / 22 / 24 / 27 / 29（下記） | 隣接版や未知レイアウトへの外挿 |
| カーネル | 観測した SAB save version 22000 / 22100 / 22400 / 22600 / 22700 / 22900 / 23100 / 23200、候補 major の 22200 / 22300 / 22500 / 22800 / 23000、zlib / zstd | 各版の全エンティティ、履歴再評価 |
| 形状出力 | 解析曲面と限定 NURBS・トリム・トレラント情報。手続き的な曲線・曲面と一緒に保存された B-spline 近似（派生形状、警告つき） | このライブラリが計算する近似、保存された近似のない手続き的形状（ねじ山のらせん） |
| IAM | UFRx schema 12（major 21 / 25）と15（30 / 31）の保存参照・配置。schema 12ではメイト・フラッシュ・挿入拘束も取得可能 | `.ipj` 解決、拘束ソルバー、native 色 |
| 状態 | 保存候補・出典・診断、明示的な未検証状態 | 現在の Model State、非表示・代替状態の確定 |
| STEP | XDE 再読込による階層・名前・剛体配置・部品 RGB・形状量の往復 | Inventor native 状態・色の独立比較 |

**候補**の segment major は、観測済みで検証済みの隣の版と同じ枠組みを持つものの、
固定した回帰用 fixture がない版です。その表は `profile_status == "candidate_stored_table"` と
警告 `candidate.profile_candidate` つきで読みます。検証済みの major は
`supported_stored_table` です。候補は major と SAB save version の一組に限ります。
21 と 22200、22 と 22300、24 と 22500、27 と 22800、29 と 23000 です。major 21 と 24 は、
バイスとリムの図面セットに含まれる公開の部品で読んでいます（回帰用の manifest にはまだ
入れていません）。major 20・23 は SHA-256 を固定した公開 IPT で回帰検証します。

`inspect_part_history_file(path)` または `python -m inventor_kit --history part.ipt` で数値パラメータ、
2D スケッチの座標（cm）・配置・寸法、フィーチャーを取得できます。
`history_tree.roots` がルート、各項目の `owner_node` と `child_nodes` が保存順の親子関係です。
End-of-Part も保持します。押し出しでは元スケッチ、操作、距離パラメータ、範囲の保存値を取得できます。
ノード番号はセグメント内の1始まり、元参照にはフラグビットも含まれます。数値パラメータは保存単位です。
IAM の拘束は `inspect_assembly_file(path).constraints` または `--assembly-records` で取得できます。
拘束パラメータ、対象ジオメトリと occurrence パスを読み取ります。再求解・編集履歴の再構築は対象外です。

IAM の完全な section-version 列は capabilities JSON に保持します。
版番号だけで受け入れず、ヘッダー・索引・レコード構造も検証します。
`MODEL_API_VERSION=2`、文書・候補・アセンブリ API version 1 を使用します。

形状変換は、平面、直線、円/楕円、円筒/円錐、楕円円筒、球面/トーラスの限定範囲、
明示 NURBS、限定 subtype 参照、円錐頂点の縮退辺、球面の円形穴、楕円円錐の同軸断面を扱います。
円形の円筒・円錐では、チャートの継ぎ目をまたぐ境界の内側の穴と、2 本の完全な縁の間の穴
（横穴やキー溝）も扱います。
ASM 22700 のトレラント情報は部分ビューで読み、保存端点と元の許容差内で一致する頂点だけを使います。
未対応の subtype・トリム・トレラント edge/coedge は元データと診断を保持し、変換時に停止します。
部分形状を完成ソリッドとして返しません。

履歴を元バイト列で保持できても、意味解析や現在状態の一致を示す証拠にはなりません。
複数データベース・複数候補を保存して返す機能と、現在状態を選択する機能は区別します。
フィーチャ再編集、履歴再構築、拘束計算、PMI/GD&T、板金展開、native 表示メッシュの読み取りは対象外です。

追加機能の[ローカル viewer](viewer.ja.md)は、変換できた IPT の B-rep と明示的に許可した IAM の保存配置を表示します。
IAM は occurrence の階層と欠落理由を保持し、部分表示には追加の明示指定を必要とします。
文書情報と保存プレビューも表示します。native 形状、アセンブリ状態、図面の対応範囲を広げるものではありません。

## 実験段階の部品書込み

[writer](part-writer.ja.md)は限定した単一solid・mm単位のIPT profileに対応します。
平面・円筒面と直線・円・楕円の辺を、CadQueryやSTEPの各配置から生成します。
IDW書込み、一般曲面、複数body IPT、元のフィーチャ履歴の復元は対象外です。
実機受入は固定した開発用形状集合とInventor buildで確認し、新規出力の
`native_validation` は `not_run` を維持します。

[アセンブリwriter](assembly-writer.ja.md)は生成IPTを平坦なIAMへまとめます。
限定profileで実機の保存・再読込・移動後の参照解決まで検証済みです。

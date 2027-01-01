# IDW読み取り・保存図面の表示

[English](drawing.md) | 日本語

対応するIDWは、通常のViewer起動で開けます。
Inventorや参照モデルの再投影を使わず、保存された2D要素を読み取ります。
**実験的な部分対応**で、schema31 / Meta8のsegment major 23・24・26・28・29（zlib）、31（zstd）が対象です。
図面全体の正確性、物理単位、シート所属の完全性、現在状態は未検証です。
IDW内の保存表示を使用し、関連するIPT/IAMの読み込みやビューの再生成は行いません。

```python
from inventor_kit import read_drawing_file

drawing = read_drawing_file("drawing.idw")
print(drawing.status, drawing.units, drawing.diagnostics)
for sheet in drawing.sheets:
    print(sheet.id, sheet.index, sheet.name, sheet.size_in_source_units)
    print(sheet.status, len(sheet.items), sheet.omissions)
    for item in sheet.items:
        print(item.id, item.geometry["kind"], item.source)
```

`read_drawing(bytes, source_id=..., limits=..., drawing_limits=...)` はバイト列を、
`read_drawing_file(path, limits=..., drawing_limits=...)` はサイズ上限付きでファイルを読み取ります。
戻り値の`DrawingDocument`、シート、要素、画像情報、geometry/style内の入れ子も変更不可です。
図形種別は`polyline`・`curve`・`text`・`image`。埋め込みPNG/JPEGは原本バイト列を保持します。
対応するmajor23・26・28のスプラインは、保存された次数・節点・制御点・重み・区間から
各非空節点区間を16分割して`polyline`として表示します。これは近似表示で、幾何誤差の保証ではありません。
楕円弧は`curve`の中心・2軸・角度区間として保持します。
描けない枠の楕円(半径が正でない、2軸が単位長・直交でない、角度区間が空または1周を超える)は解読せず、
その1件だけを省略します(`display_type_not_decoded`)。
対応するmajor31の白黒ビュー画像とmajor23・26・28のカラーRGBAビュー画像は保存画素からPNGへ変換し、そのSHA-256と元レコードの出典を保持します。
出典のバイト範囲と省略理由も取得できます。`drawing.sheet(id)`でシートを選択します。
同名シートを許容するため名前は識別キーにしません。IDは入力SHA-256と保存record・配置の識別情報を含み、異なる入力のIDを拒否します。
ファイルの移動では変わりませんが、
Inventorでの再保存をまたぐ安定性は保証しません。`api_version=1`、対応状態は実験段階です。

シートは保存された文書内の順序で並び、一意に所属を確認できる表示要素を含みます。
表示内容が欠落している、または所属が曖昧なシートは`unavailable`となり、診断に理由を残します。

`size_in_source_units`は原値の幅・高さです。`units=source_units_unverified`、
`length_unit=None`、`millimeters_per_unit=None`を維持しています。
[Autodesk APIの内部長さ単位はcm](https://help.autodesk.com/cloudhelp/2021/ENU/Inventor-API/files/UOM_Overview.htm)ですが、
それだけでは今回の保存形式の単位を証明できません。cm→mmの自動変換や寸法測定は提供しません。
表示できても`qualified=False`、`complete=False`、`current_state=unverified`です。

```sh
python -m inventor_kit.viewer drawing.idw
```

通常のローカルViewerで、シート選択、パン、拡大、全体表示、文字・曲線の表示切替、文字検索、
要素の出典確認ができます。IDW表示にはPythonの`viewer` extraは不要で、ブラウザーの3D描画器も読み込みません。
文書情報と保存プレビューだけを確認する場合は `--metadata-only` を指定します。
従来の `--experimental-drawing` は互換性のため受理しますが、指定は不要です。
`--allow-partial` を付けてもIDWの表示や単位の検証状態は変わりません。
原座標の保存内容を表示し、画面には部分表示・単位と現在状態が未検証であることを表示します。
同名シートには一覧で順番を添え、最初に表示可能なシートを開きます。
CLIの依存判定も含め、識別はCFB root CLSIDによります。
文書種別と両立しないオプションはworkerの診断として表示します。
IPT/IAM選択オプションとの併用はできません。既存のプロセスタイムアウト、シーンJSON 16 MiB上限、
画像のバイト・画素数上限とViewerバッファ上限を適用します。workerが正常終了した後に図面と画像を公開します。
選択したシートのJSONは32 MiBまで、図面のシート・画像リソースの合計は128 MiBまでです。

未対応majorは属性・保存サムネイル・診断を残します。CFB破損、非IDW入力、不正な上限値は`ValueError`になります。
各native処理段階が独立して`Limits`を適用します。プロセス全体のメモリ量や実行時間の保証ではありません。

`DrawingLimits`で図面専用のnative処理上限を指定できます。既定値が最大値で、
0以上の整数へ引き下げられます。boolは受理しません。

```python
from inventor_kit import DrawingLimits, read_drawing_file

drawing = read_drawing_file("drawing.idw", drawing_limits=DrawingLimits(
    max_sheets=32, max_views=128, max_display_items=20_000, max_output_bytes=16 * 1024 * 1024))
```

| フィールド | 既定値・最大値 | 集計範囲 |
| --- | ---: | --- |
| `max_field_values` | 1,000,000 | 文書全体の型付きフィールド処理。数値・参照・UTF-16文字などを個別に集計。大きな図面では枠が増えます(後述) |
| `max_sheets` | 256 | 保存シート参照数・候補表示空間数 |
| `max_views` | 4,096 | 図面全体で到達・解読できた保存ビュー配置 |
| `max_display_items` | 100,000 | 図面全体の配置展開後の要素数 |
| `max_polyline_points` | 1,000,000 | 図面全体の配置展開後の折れ線点数。大きな図面では枠が増えます(後述) |
| `max_text_bytes` | 16 MiB | 展開後のUTF-8文字列・ビュー名・複製するfont名 |
| `max_reference_visits` | 3,000,000 | シート所属・表示展開・画像取得の各native段階で、図面全体の参照・複製作業量。大きな図面ではシート所属と表示展開の枠が増えます(後述) |
| `max_nesting_depth` | 128 | 表示・祖先参照の探索深さ |
| `max_image_bytes` | 16 MiB | 配信する画像の合計バイト数。ビュー画像は生成PNGを集計 |
| `max_image_pixels` | 16,777,216 | 埋め込み画像の合計画素数 |
| `max_output_bytes` | 96 MiB | metadata・画像データを含むnative図面JSONの出力バイト数 |

要素・点・文字は複製前に予算を消費し、同じ定義の複数配置も集計します。
展開予算を超えると表示を破棄し、metadataと診断を残します。画像上限は表示できない画像として記録します。
JSON出力はバッファへ追記する前に検査し、超過時は`ValueError`になります。
containerの解析には`Limits.max_records`、型付きフィールドの解析には独立した`DrawingLimits.max_field_values`を使います。
後者は従来の500,000から1,000,000へ分離・拡張しました。filter-panel assemblyの実測処理数は573,482です。
型付きフィールドは引き続き値ごとに予算を消費し、どちらの上限も引き下げられます。
containerの枠付けは1レコードを2回(Metaのブロック枠とbulkの枠)数えるため、`max_records`の1枠で
枠付けできるのは約220,000レコードで、シートの多い大きな図面はそれより多く保存しています。
そこでcontainerの枠付け・型付きフィールドの解析・シート所属・表示展開は、RSeストリームの宣言バイト数1 MiBごと(端数も1つ)に
`max_records`・`max_field_values`・`max_reference_visits`の1枠を得ます。上限は4枠です
(既定値で枠付け2,000,000、型付きフィールド4,000,000、参照12,000,000)。
線の密な図面は`max_display_items`の内でも`max_polyline_points`の1枠を超える点を保存しているため、
展開後の折れ線点数も同じ枠数を得ます(既定値で最大4,000,000)。ほかの展開予算は増えません。
保存されたビュー画像キャッシュは保存サイズよりはるかに大きく展開されるため、bulkストリームの展開量も同じ枠を得ます:
1つのbulkストリームは`Limits.max_inflated_bytes`、文書全体は`Limits.max_total_inflated_bytes`の枠数倍までです
(既定値で最大256 MiBと512 MiB。Metaストリームは枠を増やしません)。
それより小さい入力(高圧縮の入力を含む)は1枠のままで、上限を引き下げるとすべての枠が下がります。
ビュー画像の元画素はストリーム展開量と`max_image_pixels`で制限し、同一ストリームは1回だけ展開します。未知のビュー形式の数、RSS、実行時間の保証ではありません。
Viewerは既定値を使い、Pythonの`Options`では`drawing_limits`を指定できます。

## 表示する内容と制限

直線・ポリライン・円・円弧・文字・画像の保存要素を表示します。
寸法、引出線、図枠、表題欄、単純な部品表は、対応する保存要素で表現されている場合に表示できます。
寸法や表の完全な意味情報を取得するAPIではありません。

対応する白黒・カラーRGBAビュー画像では、基本図・投影図・尺度・回転・隠線・切り抜きを保存解像度で表示します。
拡大してもベクトル輪郭の詳細は復元できません。未対応の画素配置・半透明形式は表示できない画像として扱い、
未解釈の表示属性がある場合は該当部分を省略して診断に理由を残します。

対応するArial/Tahomaとmajor24で観測したISOCP・ISOCP_IV25・Vafle文字はブラウザーのフォント寸法で高さを調整し、空白・個別の基線と
対応する太字・斜体を表示へ反映します。日本語にはローカルのNoto Sans CJK JP・Yu Gothic・Meiryo・Hiragino系フォントをsans-serifより先に代替指定します。
未知の文字配置や高さ補正に対応しないブラウザーでは、未検証の代替表示であることを示します。
文字幅・字形はインストール済みフォントに依存し、完全な一致は保証しません。
観測済みのAIGDT `n`はUnicode `⌀`、`x`は深さ記号`↧`に近似表示し、原文とフォント名をAPIに保持します。
代替表示にはローカルの記号用フォントを指定します。他の専用記号は対応していません。専有フォントは同梱しません。

一般的なクリッピング・重なり順・文字整列・寸法や注記の網羅性は未検証です。
円・楕円弧は固定分割の折れ線からSVGの楕円弧へ変更し、アフィン変換や解読済みの破線長を反映します。
投影後にほぼ直線となる楕円は端点と座標の極値を結ぶ線分で表示し、SVG・付属JSONへ記録します。
この処理の解析的な偏差上限は2e-9原単位で、数値の文字列化・ブラウザー描画の誤差は含みません。
スプラインは前述の近似表示です。未知の線種maskは未解釈のままで、native線種全般への対応を意味しません。
major23・28では保存カラー画像の上に対応する輪郭線・注記を重ねます。
古い保存リビジョンへの参照は同じオブジェクトであることを確認して結び付けますが、過去状態の再現は保証しません。
未対応のスケッチ状態や別セグメントの表示子要素、欠落画像は省略理由として残ります。

## 観測済みsegmentプロファイル

24 → 29 → 28 → 26の順に対応を追加しました。レジストリの版番号、ヘッダー、
圧縮方式、フィールド形式を版ごとに検査します。近い版番号や同じ圧縮方式だけで
対応とは判定しません。segment majorの数値はInventorの製品年を表しません。

| segment major | 追加した回帰入力 | 保存シート数 / ビュー数 | 表示要素数 | ビュー画像キャッシュ |
| --- | --- | --- | --- | --- |
| 24 | `Template_IACS.idw` | 1 / 0 | 70 | RGBA(実務の図面で観測)。回帰入力にビューは無い |
| 29 | `Toys-R-Us-Rex.idw` | 1 / 3 | 166 | 未対応 |
| 28 | `mateolikescats.idw` | 1 / 5 | 1,651 | RGBA。保存キャッシュ1件を確認 |
| 26 | `RespiraWorks.idw`、`starliliko.idw` | 1 / 3、1 / 0 | 543、90 | RGBA |
| 26 | `RespiraWorks-bottom-assembly.idw`、`RespiraWorks-filter-panel-assembly.idw` | 1 / 3、1 / 4 | 550、28,820 | RGBA。保存キャッシュ2件を確認 |
| 26 | `RespiraWorks-bottom-part.idw` | 1 / 1 | 652 | RGBA |

点列の型番号は、そのセグメント内の型テーブルから解決します。major26・28・29で観測した
三角形列は、保存された矢印形状として塗りつぶして表示します。major28では観測済みの
スプライン・楕円・注記配置の形式も追加しました。major26でもスプライン・バルーン・改訂表と
観測済みの断面図・詳細図の配置に対応し、filter-panel assemblyはViewerで28,820要素を表示できます。
bottom-partの図面は、穴の注記と直列寸法の組を固定します。どちらも局所表示を1つ持つシートのノードで、
共通の局所表示の形式で枠付けし、文字(直径記号つきの穴の注記3つと、直列寸法2組の値)を表示します。
スタイル・ビュー参照・配置・出典の共通部分を共有し、同じ内容のシートJSONを
42,384,840 bytesから29,480,621 bytes（約28.1 MiB）へ削減しました。要素ID・出典情報・省略理由と32 MiBの制限を維持しています。

この表は固定した実ファイルの回帰検証結果です。元の5件について原本を保持した
Inventor 2027.1のAPI/PDFを採取し、用紙寸法と11ビューの位置が一致することを確認しました。
対応したPDF三角形93個の頂点の最大差は0.04381 mmで、位置・尺度のフィッティングはしていません。
追加の保存三角形2個は単独のPDF三角形との対応が未確認です。全件がInventor上でdirtyとなり、
3件では外部モデル参照が欠落していました。現在状態・一般的な単位・完全な描画精度の認定ではありません。
今回の証拠に基づき、major24/26/28の外枠、major24のcolor mask 8、major26/28の局所注記と
major26の穴テーブル配置も追加しました。`measure_drawing_profiles.py`で入力・採取物の
ハッシュ検証と限定した比較を再実行できます。採取物本体は配布しません。
全て`experimental_partial`です。未知の曲線形式・色・フォント・未解決参照は、省略理由や
フォントの代替表示として明示します。major26のSMで観測した円・円弧suffix 1は、塗りつぶし円と
弦で閉じた円弧として表示します。RespiraWorksの14件はPDF頂点との最大差0.03489 mmで対応しました。
major28では観測済みバルーン配置とSMの塗りつぶし円も追加しました。`assembly3exp.idw`の円10件は
PDF頂点と最大差0.04391 mmで対応しました。major28の塗りつぶし円弧や他のsuffixは未対応です。major29・28の線幅比例、major26の固定基準で
観測した隠線パターンも追加しました。保存スタイルは公称値を保持し、SVGでは照合済みの直線に
端点調整を適用します（後述）。曲線の位相・表示範囲全体は未検証です。

追加のAPI/PDF採取は10図面・25ビュー・32,276曲線セグメントを対象にしました。major28のDLで観測した
boolean mask=2、値0は、非表示として扱います。対象166要素すべてがAPIの非表示セグメントと対応し、
うち14件は端点のみの比較です。値1や他の版には解釈を広げていません。major26のfilter-panel assemblyでは
楕円14,958件を追加し、各17評価点とPDF線の距離は最大0.04461 mmでした。API端点は14,940件が
0.0001 mm以内で対応し、18件はこの閾値で未対応です。これは連続曲線全体の誤差保証ではありません。
さらにスプライン4,270件を追加し、全件のAPI端点が0.0001 mm以内で対応しました。
楕円を含む19,228曲線の計339,804標本点はPDF線の標本点から最大0.05278 mm以内でした。
バルーン・改訂表の追加117要素のうち線・円の84件も標本点の距離が最大0.06429 mm以内でした。
追加の断面図は951要素、詳細図は755要素を表示し、詳細図の矢印2個はPDF頂点と最大差0.03364 mmで対応しました。
ただし断面図・詳細図の一部の曲線はPDF標本点の比較閾値を超え、破線・表示状態・クリッピングの完全一致は未認定です。
全10件は採取時dirtyで、8件に外部モデル欠落があり、原本の前後ハッシュと文書状態は一致しました。
major24の検証入力はテンプレートのみで、ビュー配置・ビュー画像キャッシュ・拡張レコードは実務の図面で観測したものです(下記)。埋め込みPNG/JPEGはビュー画像キャッシュと別に扱います。
追加版の物理単位・現在状態・native描画精度・独立holdoutでの受入判定は未検証です。

major15〜22(Inventor 2011〜2018)・25(Inventor 2021)・27・30は本番の図面で観測した版で、native採取はありません。
**候補プロファイル**(`idw-rse31-meta8-majorNN-…-framing-candidate`)として枠付けします。
major27はmajor26の30バイト文書プレフィックスにmajor28のレイアウト、major30はmajor31のzstd・
モノクロのビュー画像キャッシュ・PART31のApp segment Metaレイアウトを使います。
major30のビュー配置はmajor26〜29と同じく参照リストが2つで(3つ目のリストはmajor31だけ)、
スプライン・楕円・SMの塗りつぶし円と、局所・引出線・スケッチ・表・枠・外部の注記配置はmajor25〜28の形式で枠付けします。
major15〜22はmajor23のレイアウトとmajor24・26・28の枠(border)配置を使い、シート定義のlinksレイアウトが合わないときは
先頭のキーだけの観測(`idw-sheet-links-prefix-fallback`、シート名なし)を残します。
major15〜22のビュー配置は古い並びです: ビューのフラグが16ビット、2つのビュー参照リストの間に16ビットの語、
末尾に未解釈の1バイト(major15)または2バイト(`view_tail_unresolved`)が付きます。
major25はmajor26のレイアウト(文書プレフィックス、シート定義の末尾、フォント表、レイヤのプレフィックス、
RGBAのビュー画像キャッシュ、索引フラグ0の三角形バッチ、major26の拡張レコード、枠・局所表示・塗りつぶし円の配置)を使い、
FBAttributeSegmentはmajor24と同じく枠付けします。ビュー配置の末尾GUIDは無く、major23が持つ局所表示レコードも枠付けします。
実務のmajor24の図面のビュー配置はmajor23と同じ並びで(ビューのフラグが32ビット、参照リストが2つ、末尾GUIDなし)、
ビュー画像キャッシュはRGBAの形式です。ビュー配置を枠付けしてビューの保存された線を表示し、保存されたキャッシュを画像にします。
拡張レコードもmajor23の形式で保存されています。ビューのスプラインと楕円、シートの2種類のスケッチ配置と表の表示を枠付けして表示します。
このプロファイルでこれらの形式を固定する入力はありません。
major25・26・28の局所注記表示とmajor23が持つ局所表示レコードはどの世代でも、major26・28の引出線表示は
major11〜24・26・28〜31で同じ形式で枠付けし、major27では枠の配置も枠付けします。
穴の注記と、実務の図面が持つそのほかの注記ノード(引出線つきの注記、累進・直列寸法の組、枠、表)は、
観測した世代で同じ局所表示・引出線表示の形式で枠付けします。major11〜14とmajor15〜22は、それぞれまとめて扱います。
挙げていない世代のノードは省略(`sheet_node_not_decoded`)のままです。
表示は`experimental_partial`で、認定した項目はありません。

表示の参照は、どのプロファイルでも履歴の対象コンテキストを指すことがあります。文書の最後の保存で書き直されなかったシートの
保存表示は、保存した時点のコンテキストを指したままです(nativeのmajor23の保存、本番のmajor24〜27・29〜31の図面)。
対象自身の順序付きリビジョン範囲の中にあり、オブジェクトの作成以後である場合だけ受け入れます。
別segmentの子を持つ表示グループも、どのプロファイルでもシートごと捨てずにそのグループだけ省きます
(`cross_segment_display_children_not_supported`。nativeのmajor23の保存と本番のmajor29の図面)。

major11〜14(Inventor 11、2008〜2010)も本番の図面で観測した版で、native採取はありません。
**候補プロファイル**として枠付けします: `idw-rse29-meta6-major11-zlib-framing-candidate`、
`idw-rse30-meta7-major12-zlib-framing-candidate`(13も同様)、`idw-rse31-meta7-major14-zlib-framing-candidate`、
型付きフィールドは`idw-majorNN-typed-fields-candidate`です。RSeDbのschema 29・30はschema 31と同じヘッダと
レジストリ項目を持ちますが、レジストリの末尾は識別子ではなくクラス名の2つのリストで、schema 29のノードは18バイトです。
schema 29・30は図面だけで受け入れ、部品・アセンブリは引き続きschema 31が必要です。
Meta stream version 6・7の本体はversion 8と同じ並びで、version 6は2つの時刻の間に4つ目の状態語と32ビットの時刻値を持ちます。
各プロファイルは観測したMeta版だけを受け入れ(major11は6、major12〜14は7)、展開の前に判定します。

これらの版はmajor15のレコード配置を使いますが、レコード内のクラス層と入れ子の区間がそれぞれ、
その長さを書いたu32の区切りで終わります。Metaのブロック表は各レコードの長さの語の後に同じ値を区間の前順で並べるため、
これらの語はレコードの枠ではありません。保存された参照はレコードだけを数えます。
読み取ったレコードは並べられた区間をちょうど閉じる必要があり、先頭だけを観測するレコードの未読部分に置けるのは
クラス層の区切りだけで、それぞれ自分の位置で照合します。これらのブロック表では`Limits.max_records`が
語数ではなくレコード数を制限し、枠付けは区切りを1回だけ計上します。
版ごとの観測した違い: major12は文書の36バイトの区間の最初の層の境界がmajor13・14より4バイト後ろで、
文字レコードの末尾の0バイトがありません。major11はこの2つに加えて、点列の末尾の0バイトとレイヤ割り当ての
フラグのバイトが無く、レイヤのフラグは3バイトではなく1バイト、フォント項目の末尾は2つのfloatと3つのフラグではなく
1つのfloat、ビュー配置にはmajor12〜15が持つ末尾の未解釈の1バイトがありません。これらの版では点マーカーの末尾の
バイト列を層の区切りが分けるため、2つのfloat・short(major11はbyte)・語として未解釈のまま残します。
シート定義はmajor15〜22と同じく先頭のキーだけを観測します。枠(border)の配置、major15〜22で枠付けする局所注記表示と
引出線表示、RGBAのビュー画像キャッシュ、索引フラグ0の三角形バッチを読み、色マスク8はほかのプロファイルと同じく読みます(後述)。
表示参照が表示のルートを指さない表の配置、画像の配置、塗りつぶしの注記円は
省略のままです。表示は`experimental_partial`で、認定した項目はありません。これらの版の大きな図面も、
ほかのプロファイルと同じく上記の入力の大きさに応じた枠を使います。

major 6〜10(Inventor 6〜10)も、古い入れ物に入った本番の図面で観測し、候補プロファイルとして枠付けします
(`idw-rse16-meta3-major6-zlib-framing-candidate`から`idw-rse26-meta5-major10-zlib-framing-candidate`まで)。
古い入れ物では、保存した状態ごとに`/RSeStorage`の下の`V<n>`というストレージがあり、その中のRSeDb
(schema 12・16・21・26)が、長いヘッダ・参照する文書の一覧・セグメントのレジストリそのものを持ち、Meta・B・
版の表のストリームが同じストレージに並びます。RSeSegInfoはありません。RSeDbは先頭から順に最後のバイトまで読み、
形で探す所はありません。RSeDbは、自分が入っているストレージの名前を持っていなければなりません。
ストレージが複数ある図面は、番号のいちばん大きいものを読み(`rse.database_storage_selected`。候補の規則)、
ほかのストレージのストリームは`storage_not_selected`として一覧に出します。レジストリの項目は、schema 12・16が
型の語が1つで、参照ごとに語が付き、ノードの一覧も末尾もありません。schema 21は型の語が1つ、schema 26は
schema 29と同じです。古い入れ物を読むのは図面だけです。

Meta streamはversion 3(major 5〜7)・4(major 8・9)・5(major 10)で、プロファイルが展開の前に選びます。
ヘッダと本体はversion 6と同じで、違うのは表2つです。節2の1行は、version 3が32バイト(版の表を持たない図面で、
行の先頭が版の識別子そのもの)、version 4が20バイト(後の版の行に未解釈の10バイト)です。節7の項目は
固定長ではなく、後の版の1件と同じ32バイトで始まり、そのセグメントを持つデータベースの識別子と、文字数付きの
文字列が続きます。文字列は区切るだけで開きません(`MetaReferenceTable.entry_offsets`が各項目の開始位置)。
版の表のversion 1・2は固定長の項目(識別子と、未解釈の4バイト・20バイト)です。Bストリームの入れ物のバイトは、
major 8までが3、major 9からが4です。

major 6〜10のレコードは、層の区切りのあるmajor11の配置で、観測した違いは次のとおりです。文書のシート一覧の前の
3つ目の区間は、major 6〜9で4バイト短くなります。major 6〜8の配置には、表示参照と定義参照の間の1バイトが
ありません。ビュー配置はスタイルの語で終わり、保存したビュー画像キャッシュの範囲を持ちません。画像を置けないので、
ビューは残し、画像は省略にします(`view_cache_bounds_absent`)。major 6〜8の点マーカーは、2つのfloatの直後で
層が終わります。三角形バッチの末尾の2語は0とは限りません。major 6〜8の属性リストは空きの欄を0の項目として
持つので、読み飛ばします。major 9のレイヤ定義は、名前の前が20バイト長く、名前と次の語が入れ子の区間に入ります。
拡張レコードで枠付けする変換付きの表示は、major 8〜10で2語長くなります。

major 6〜8にはレイヤの表がありません。要素の線幅と線種は、マスク1の線の上書きに入っています。その区間の末尾は
floatが1つ(major 6・7)か2つ(major 8)で、後ろに語が1つ続きます。list typeが2のとき、線幅と破線の長さを
元の単位で持ちます。本番の図面では、長さは線種の基準の並びに線幅を掛けたもので、鎖線は実線よりずっと高い割合で
円の中心を通ります。もう1つ観測した形(list type 0・線幅1)は長さではないので、継承した線を残します
(`stroke_override_form_not_interpreted`)。これより後の版は、今までどおりマスク8だけを読みます。

本番のmajor 6の図面は、紙の面の楕円を専用のレコードで持ちます(doubleが10個: 中心・半径2つ・2×2の行列の
行としての軸・角度の範囲)。major 6で、軸が鏡映になっているもの(観測した形)だけを読みます。半径は行の順に
掛かります(同じビューの線が、その軸の端で楕円に接します。半径を入れ替えると1本も接しません)。角度の向きは
確定していません。観測した図面では、1つの楕円の弧は同じ見た目で、合わせてちょうど何周かになります。
そのため、閉じていない弧は表示したうえでフラグを付けます(`planar_ellipse_arc_sense_unverified`)。
後の版も同じレコードを持ちますが、読み方を確かめていないので未デコードのままです。

これらの版で読まないもの: シートセグメントの色・線・真偽の属性(注記は既定の色と線幅になります)、
シートセグメントの点のレコード、画像の配置(短いレコード)、一部の三角形バッチ、ほかのマスクの線の上書き。
major 5(RSeDb schema 12)は枠付けだけです。シート一覧・三角形バッチ・ビュー配置を確定できていないので、
保存表示の無い図面として終わります。表示は`experimental_partial`で、認定した項目はありません。

一覧にないその他の版、ほかのRSeDb schema、部品・アセンブリの古い入れ物は未対応のままです。
[check_legacy_drawings.py](../scripts/check_legacy_drawings.py)は手元のディレクトリにある非公開のmajor 6〜14の
図面を再確認します(`--input`または`INVENTOR_KIT_LEGACY_DRAWINGS`)。構造の件数だけを出し、公開の回帰入力には
含めません。

上記の本番の図面では、1件の値のためにシート全体を捨てる代わりにフラグを付けて残す許容も追加しました:
ノード数0のレジストリ項目、全プロファイルでの空の表示属性リスト、3の倍数(最大3,072頂点)の
保存三角形バッチ、native major31の組以外の継承線幅-1(`stroke_override_width_inherited_unverified`)、
上書き線幅0(`stroke_override_width_zero_unverified`、本番のmajor17・25の図面で観測。継承した線幅を残す)、
線幅0のレイヤ(`layer_width_zero_unverified`)、major25以降のシート定義でシート名の後ろにある2つの文字数付きの文字列
(`sheet_link_text_unresolved`と`sheet_link_second_text_unresolved`。何の名前かは未確定)、
major29以降でその文字列の後ろに残るバイト(`sheet_link_tail_unresolved`、バイト列を保持)、
線の上書きスタイルの長さ0の破線(点。AutoCADの線種定義と同じ表し方で、`style.dash`には0のまま残し、
SVG出力では線幅と同じ長さで描画)、未デコードのビュー画像キャッシュ(`view_cache_not_decoded`)、
範囲が空の箱のビュー画像キャッシュ(`view_cache_bounds_empty`、最小が`+DBL_MAX`・最大が`-DBL_MAX`。
ビューは画像なしで残す)、
不正な画像配置(`unsupported_image_placement`)、major24 以外の色マスク 8
(`display_color_mask8_unverified`、native と照合済みの major24 と同じ並びで読み、部分木を捨てない。
本番の多くの版の図面で観測)。ほかの色マスクは従来どおり部分木を省きます
(`display_color_mask_not_interpreted`)。束縛できなかったシートにはSM segment探索時の
エラーを`space_binding: …`として残します。

fixture manifestには取得元コミット・サイズ・SHA-256を固定しています。
CAD入力は検証用に別途ダウンロードし、配布物には同梱しません。manifestは再配布権を付与しません。
既存のmajor23・31を含む9図面、283,487レコードを回帰inventoryで検証します。

## 表示要求とシート配信

`drawing.render_sheet(sheet_id=sheet.id, allow_partial=False)` は、mm単位の表示データを要求する入口です。
無効なシートID・他の入力のIDは、コード`drawing.invalid_sheet_id`の`DrawingDisplayError`になります。
単位・配置が未確定の場合は、`allow_partial=True` でも `DrawingDisplayError` を返します。
例外の `sheet_id`、`diagnostics`、`omissions` から理由を確認できます。
現行の全描画プロファイルは物理単位が未検証なので、この入口での表示はまだ受理されません。
`sheet.items` と通常のViewerは、物理単位へ変換せず、対応する保存内容を原座標で表示します。
`content_coverage=unknown`、`snapshot_kind=saved`、`reference_freshness=unverified` を保持します。

Viewerは選択したシートを必要に応じて読み込み、切替前の古い応答は表示しません。
シートと画像のリソースを検査してから配信します。
シート配信形式v4では出典情報を含むスタイル、ビュー・出力レポートの要素参照、配置と出典の共通部分を共有します。
要素IDは入力・シート・segment・配置・recordから元と同じ値を復元します。不正な索引・バイト範囲・重複IDは
表示前に拒否し、v1・v2・v3も読み込めます。RustからPythonへの内部転送でも同一スタイルを共有し、
96 MiBの出力上限を維持します。Python APIとダウンロードするSVG・レポートの形式は維持します。
シートJSONは個別32 MiB、シートJSONと画像の合計は最大128 MiB（Viewerのbuffer上限で縮小可能）です。
metadataの16 MiB上限は別に維持します。これらはRSSや実行時間の保証ではありません。

### 保存ビューの読み取り

`sheet.views` は、変更不可の `DrawingView` を返します。入力に結び付いたID、
名前、キャッシュ境界、配置行列、画像参照、対応する要素ID、出典を取得できます。
Viewerのビュー一覧から、対応する保存要素を選択・強調表示できます。
配置行列はキャッシュの配置を表し、画像に焼き込まれた回転角は表しません。
`rotation`・`parent_view_id`・`view_type` は未解読の場合 `None` です。
キャッシュがない場合は `image_reference` と `cache_bounds` が `None` になります。
境界と行列は原座標を保持し、切り抜き範囲の確定には使いません。
`max_views` は解読できた配置数を図面全体で制限します。未知のビュー形式は省略として残ります。

## レポートとオフラインSVG

```python
from inventor_kit import read_drawing_file

drawing = read_drawing_file("drawing.idw")
report = drawing.report()  # JSON化できる一覧、原文、省略理由
sheet = drawing.sheets[0]
detailed = drawing.report(sheet_id=sheet.id, details=True)
svg = drawing.to_svg(sheet_id=sheet.id, allow_partial=True)  # str
saved = drawing.export_svg("sheet.svg", sheet_id=sheet.id, allow_partial=True)
```

`export_svg`はSVGと`.svg.json`を新規作成し、どちらも上書きしません。
付属JSONは[図面レポートv1](../schemas/drawing-report-v1.schema.json)で、入力・出力のハッシュ、
原文とfont情報、保存ビュー参照、出典、省略理由を記録します。画像バイト列はSVGに埋め込み、JSONには含めません。
`to_svg`・`export_svg`は部分出力への明示的な同意が必要です。`max_bytes`は32 MiB以下に制限でき、
複数シートの文書ではID指定が必要です。表示不能なシートや別入力のIDは`DrawingDisplayError`になります。
APIの`report()`は辞書を返し、CLIのJSON化はサイズ上限付きで、複数入力のJSONLにも対応します。

Viewer・Python API・CLIは共通のSVG描画処理を使います。
Viewerの**Save partial SVG**で画像を埋め込んだ選択シートを、**Save report**で出典JSONを保存できます。
拡大、検索、選択、文字・曲線の非表示操作にかかわらず保存シート全体を出力します。
Viewerのサーバーを停止した後もネット接続なしで開けます。
SVGには入力とシートの識別情報を含め、未検証の原座標とピクセルの表示領域を使用します。mmを意味しません。
フォントは埋め込まないため、インストール済みフォントやブラウザーの高さ補正対応によって表示は変わります。
XMLで扱えない文字はSVG内のみ置換し、JSONには原文を保持します。
SVG保存によってmm単位の`render_sheet`が利用可能になるわけではなく、現在状態や注記の意味も未検証です。

## 単位精度と一般線種の検証

[精度測定器](../scripts/measure_drawing_precision.py)は、固定した4単位制御図面について、
保存座標・APIのcm値・SVGの線座標・native PDFの座標を別々に比較します。
縮尺合わせや位置合わせは行わず、0.001 mmの判定と実測誤差を記録します。
既存の400 dpi PDFでは線座標に最大0.028 mm、用紙に最大約0.139 mmの差があり、
精度基準に使えません。保存座標とAPI値の一致は、この4つの保存入力だけの証拠です。
一般IDWの物理単位や印刷精度の認定にはなりません。実行には非配布の取得済み制御図面、
`pdfinfo`、`mutool`が必要です。

```sh
python scripts/measure_drawing_precision.py --input /path/to/units --output precision.json
```

[線種採取スクリプト](../scripts/create_drawing_linetype_controls.ps1)は、標準15線種の
レイヤー継承・個別上書きと、線幅・尺度・線幅連動を分けた38ケースのIDW/API/PDFを新規作成します。
Windows PowerShell 5.1で、Inventorを起動し既存文書をすべて閉じて実行します。
既存のIDWやグローバルスタイルは更新しません。取得後の検査も認定とは別です。
Inventor 2027.1（major31）で38ケースを採取・照合し、実験的decoderに標準15線種の
レイヤー配列と線幅連動を追加しました。レイヤー・bindingの尺度が観測済みの1である場合に限定します。
個別指定の保存配列には既に倍率が含まれるため、二重に拡大しません。
保存IDと[APIのLineTypeEnum](https://help.autodesk.com/cloudhelp/2024/ENU/Inventor-API/files/LineTypeEnum.htm)は
別の数値体系です。名前や列挙値だけからdash配列を割り当てません。

```powershell
.\scripts\create_drawing_linetype_controls.ps1 -OutputDirectory C:\Evidence\linetypes-new
```

```sh
python scripts/validate_drawing_linetype_controls.py --input /path/to/linetypes-new --output acquisition.json
```

出力先は新規のパスを指定します。未取得・getter失敗・保存後変更・重複・入力ハッシュ不一致を拒否します。
採取検査は成功時も`pattern_mapping_qualified=false`を維持します。
固定した実データでdecoderの公称配列とPDF直線モデルを別に検証します。

```sh
python scripts/measure_drawing_linetypes.py --input /path/to/linetypes-new --output linetypes.json
```

native PDFは線の端点に合わせて破線周期・位相を調整します。Viewerと保存SVGも、観測済みの
2点直線には周期を整数個に調整し、両端に半分の破線を配置します。major31の標準線種38ケースでは、
実際のSVG描線端点がPDFと最大0.00265 mmの差で一致しました（判定基準0.01 mm）。
major26/28/29の観測済み隠線と、major24の短い投影記号線にも適用し、1周期未満の線は
「線・空白・線」を3等分します。採取済み6図面の197直線中175件がPDF端点と0.05 mm以内で一致し、
微小線や重なる描線など22件は対応未確定です。major24は短い線のみ、major31は1周期以上のみが対象です。

原座標・公称dash配列・出典は変更せず、保存スタイルの`dash_phase_and_fit_unverified`も保持します。
SVGの`data-dash-rendering`と付属JSONの`export.dash_rendering`で適用数と公称表示の残数を確認できます。
曲線・3点以上の折れ線、未観測パターン、周期数の丸め境界などは公称表示のままです。
曲線の位相、major23のレイヤー線種、カスタム`.lin`、未観測の尺度、独立holdoutは未検証です。
スケッチへの既定値の明示設定が実線の上書きを作るため、collectorは継承プロパティに触れません。
観測済みmajor31の既定線幅値はレイヤー幅を継承し、シート全体を表示不能にする問題も修正しました。

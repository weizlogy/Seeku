param (
  [string]$query
)

$OutputEncoding = [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)

# クエリ内のシングルクォートをエスケープして安全性を高めます。
$escapedQuery = $query.Replace("'", "''")

# SystemIndex（Windows Search）に問い合わせます。
$searchQuery = "SELECT System.ItemUrl, System.ItemName FROM SYSTEMINDEX WHERE System.ItemName LIKE '%$escapedQuery%' ORDER BY System.ItemName"

# COM 経由で接続します。
$conn = New-Object -ComObject ADODB.Connection
$conn.Open("Provider=Search.CollatorDSO;Extended Properties='Application=Windows';")
$rs = $conn.Execute($searchQuery)

# 結果を JSON で出力します。
$result = @()
while (!$rs.EOF) {
  $path = $rs.Fields.Item("System.ItemUrl").Value
  $name = $rs.Fields.Item("System.ItemName").Value

  # Windows Search はパスを持たない項目を "file:" として返します。
  # スキームを除いた残りが空なら開けない結果なので除外します。
  # （パスが空のままだと fs::metadata が os error 3 になり、
  #   フロントエンドの keyed each のキーも重複します）
  $pathWithoutScheme = $path -replace '^file:', ''
  if ([string]::IsNullOrWhiteSpace($pathWithoutScheme)) {
    $rs.MoveNext()
    continue
  }

  $result += [PSCustomObject]@{
    Path = $path
    Name = $name
  }
  $rs.MoveNext()
}

# JSON 形式で標準出力に出力します。
$result | ConvertTo-Json -Compress

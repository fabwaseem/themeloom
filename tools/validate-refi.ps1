# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
# Checks exported REFI-QDA files against the official schemas. Usage:
#   pwsh tools/validate-refi.ps1 file.qdpx [file.qdc ...]
$bad = 0
foreach ($file in $args) {
  $isBook = $file -like '*.qdc'
  $xsd = Join-Path $PSScriptRoot ($isBook ? 'refi/Codebook.xsd' : 'refi/Project.xsd')
  $settings = [System.Xml.XmlReaderSettings]::new()
  $settings.ValidationType = 'Schema'
  $null = $settings.Schemas.Add([NullString]::Value, $xsd)
  $settings.ValidationFlags = $settings.ValidationFlags -bor [System.Xml.Schema.XmlSchemaValidationFlags]::ReportValidationWarnings
  $script:problems = @()
  $settings.add_ValidationEventHandler({ $script:problems += $_.Message })
  $zip = $null
  if ($isBook) { $stream = [IO.File]::OpenRead((Resolve-Path $file)) }
  else {
    $zip = [IO.Compression.ZipFile]::OpenRead((Resolve-Path $file))
    $stream = ($zip.Entries | Where-Object { $_.FullName -like '*.qde' })[0].Open()
  }
  $reader = [System.Xml.XmlReader]::Create($stream, $settings)
  while ($reader.Read()) { }
  $reader.Close(); $stream.Close(); if ($zip) { $zip.Dispose() }
  "{0}: {1}" -f (Split-Path $file -Leaf), ($problems.Count ? "$($problems.Count) problems, first: $($problems[0])" : 'valid')
  $bad += $problems.Count
}
exit [Math]::Min($bad, 1)

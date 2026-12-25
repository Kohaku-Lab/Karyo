import { mkdirSync, writeFileSync } from "node:fs"

const page = `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="robots" content="noindex">
<title>Karyo</title>
<style>:root{color-scheme:light dark}body{display:grid;place-items:center;min-height:100vh;margin:0;font:1.25rem system-ui,sans-serif}</style>
</head>
<body><p>In preparation.</p></body>
</html>
`

mkdirSync("dist", { recursive: true })
writeFileSync("dist/index.html", page)
writeFileSync("dist/robots.txt", "User-agent: *\nDisallow: /\n")

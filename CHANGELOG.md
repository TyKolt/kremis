# Changelog

All notable changes to Kremis are documented in this file.

## [0.27.0] - 2026-12-20

### Features

- *(mcp)* Kremis_certify certifies the query a tool ran and returns the certificate ([`b6b82fb`](https://github.com/TyKolt/kremis/commit/b6b82fbf182f9407ed4973fb135a2249ebfff55e))

## [0.26.0] - 2026-12-20

### Features

- *(release)* Ship kremis.mcpb and publish it to the MCP Registry ([`d7b6420`](https://github.com/TyKolt/kremis/commit/d7b6420100f8109896c0a14fbe60764488954263))

### Documentation

- Document the prebuilt release archives ([`d0d4320`](https://github.com/TyKolt/kremis/commit/d0d4320da9717d73c08917a05bd0dc57e0c4f2ee))

## [0.25.0] - 2026-12-20

### Features

- Queries take entity IDs; the MCP bridge speaks only entities ([`faebde4`](https://github.com/TyKolt/kremis/commit/faebde4adfc13f9a5cd488d12de767ff37302c34))

## [0.24.0] - 2026-12-20

### Features

- *(mcp)* Kremis_ingest_sequence relates entities through the MCP bridge ([`617e5f4`](https://github.com/TyKolt/kremis/commit/617e5f42604109196d32a73e99ad5ede2b1cf0a5))

### Documentation

- *(api)* POST /signals links every pair of adjacent signals ([`3a02284`](https://github.com/TyKolt/kremis/commit/3a022845b5259c7beb2dce05773c658914bd0ef6))

## [0.23.2] - 2026-12-20

### Bug Fixes

- *(mcp)* A bridge gave up when the server it started could not open the database ([`a21d973`](https://github.com/TyKolt/kremis/commit/a21d973096661537ebeea3bf22170589621deb27))

## [0.23.1] - 2026-12-20

### Bug Fixes

- *(mcp)* On Windows the server a bridge started held the MCP client's pipes ([`7336efb`](https://github.com/TyKolt/kremis/commit/7336efbddb6b7d23b41411516bdc64fa43edd6b1))

## [0.23.0] - 2026-12-19

### Features

- *(cli)* Run CLI commands while a server holds the database ([`23eab22`](https://github.com/TyKolt/kremis/commit/23eab226ca9e1ef62dd0fc061b8b5a3cc7f43c6a))

## [0.22.0] - 2026-12-19

### Features

- *(mcp)* Kremis-mcp starts and shares the server for its database ([`af354e1`](https://github.com/TyKolt/kremis/commit/af354e168332e964f29352c6ef402f69f3c16e4c))

### Dependencies

- *(deps)* Bump the rust-all-updates group with 2 updates ([#133](https://github.com/TyKolt/kremis/issues/133)) ([`c7a01cc`](https://github.com/TyKolt/kremis/commit/c7a01cc38a98472179d91bf4686f056f7874af58))

## [0.21.8] - 2026-12-09

### Bug Fixes

- *(core)* Strongest_path reported an existing path as absent at its search bounds ([`f9a9996`](https://github.com/TyKolt/kremis/commit/f9a999630185f529a281cf74cf9de94eb12bf126))

## [0.21.7] - 2026-12-08

### Bug Fixes

- *(cli)* Export failed on a bare output file name ([`e44d366`](https://github.com/TyKolt/kremis/commit/e44d366aca2d025b69ce163831b5d19fb0452d28))

### Documentation

- *(mcp)* The protocol line pinned an rmcp minor it could not keep ([`b730630`](https://github.com/TyKolt/kremis/commit/b7306309ab79a89c78150f7d926ed853e768f681))

### Dependencies

- *(deps)* Bump serde_json 1.0.154 -> 1.0.157, url 2.5.8 -> 2.5.9, cookie 0.18.2 -> 0.18.3 (RUSTSEC-2026-0592, -0594, -0649, -0650, -0659) ([#130](https://github.com/TyKolt/kremis/issues/130)) ([`afd3ff6`](https://github.com/TyKolt/kremis/commit/afd3ff6be70aba1f02da321084a6f23847693908))
- *(core)* Move to redb 5.0 ([#131](https://github.com/TyKolt/kremis/issues/131)) ([`f87d3c2`](https://github.com/TyKolt/kremis/commit/f87d3c29727099726bb42c389e2c4a74bb658ae5))
- *(deps)* Bump the rust-all-updates group across 1 directory with 5 updates ([#132](https://github.com/TyKolt/kremis/issues/132)) ([`88a9a31`](https://github.com/TyKolt/kremis/commit/88a9a31dc5a95b61e3a6aec8518da8232e12e56f))

## [0.21.6] - 2026-11-19

### Bug Fixes

- *(deps)* Ship the dependency advisories closed since v0.21.5 ([`f3a6b2f`](https://github.com/TyKolt/kremis/commit/f3a6b2fb625854d4f6dd02fea703834597fed3b7))

### Dependencies

- *(deps)* Bump the rust-all-updates group with 2 updates ([#84](https://github.com/TyKolt/kremis/issues/84)) ([`0caf484`](https://github.com/TyKolt/kremis/commit/0caf4848c0e541bccebf8ddd39b5bf7761aeecba))
- *(deps)* Bump quinn-proto 0.11.15 -> 0.11.19 (RUSTSEC-2026-0338..0342) ([#91](https://github.com/TyKolt/kremis/issues/91)) ([`d51ad7a`](https://github.com/TyKolt/kremis/commit/d51ad7a01041d864c04a734b7d64945064b9b702))
- *(deps)* Bump the rust-all-updates group across 1 directory with 3 updates ([#85](https://github.com/TyKolt/kremis/issues/85)) ([`6c84611`](https://github.com/TyKolt/kremis/commit/6c84611336b27b6f713753cee54a59f2536e52de))
- *(deps)* Bump rustls 0.23.45 -> 0.23.46 (RUSTSEC-2026-0346..0349) ([#96](https://github.com/TyKolt/kremis/issues/96)) ([`1c7ce3a`](https://github.com/TyKolt/kremis/commit/1c7ce3a3e3fb6e737a116e66e8ecf3280cae2862))
- *(deps)* Bump rustls-webpki 0.103.15 -> 0.103.16, webpki-root-certs 1.0.7 -> 1.0.10 (RUSTSEC-2026-0382, -0383) ([#98](https://github.com/TyKolt/kremis/issues/98)) ([`64c6aba`](https://github.com/TyKolt/kremis/commit/64c6aba5912f533b4bd8ec5ee9db23f43dae4778))
- *(deps)* Bump the rust-all-updates group across 1 directory with 5 updates ([#97](https://github.com/TyKolt/kremis/issues/97)) ([`aee0fb5`](https://github.com/TyKolt/kremis/commit/aee0fb54bcea6d3808202d61098cc0417abe9d5e))
- *(deps)* Bump rmcp 3.5.1 -> 3.9.0 (RUSTSEC-2026-0457, -0461, -0462) ([#104](https://github.com/TyKolt/kremis/issues/104)) ([`27fb435`](https://github.com/TyKolt/kremis/commit/27fb435760126aaedfce1ad10105137a4c66c458))
- *(deps)* Restore the windows-sys edges #104 rewrote ([#106](https://github.com/TyKolt/kremis/issues/106)) ([`ef3b447`](https://github.com/TyKolt/kremis/commit/ef3b447b6ac15538e6f9101c992abb03b7cb948c))
- *(deps)* Bump the rust-all-updates group across 1 directory with 3 updates ([#105](https://github.com/TyKolt/kremis/issues/105)) ([`98014a7`](https://github.com/TyKolt/kremis/commit/98014a7a484326939e6839a1660f7c2b673307cb))
- *(core)* Drop postcard's heapless default, bump quinn-udp and rustix ([#120](https://github.com/TyKolt/kremis/issues/120)) ([`59e3b1e`](https://github.com/TyKolt/kremis/commit/59e3b1e5b2112cc3a55a9bd9bf5496a006b04043))
- *(deps)* Bump the rust-all-updates group across 1 directory with 3 updates ([#121](https://github.com/TyKolt/kremis/issues/121)) ([`e73dbbd`](https://github.com/TyKolt/kremis/commit/e73dbbda9704c84e2c0e85cab775d01ce9abcd93))

## [0.21.5] - 2026-09-25

### Bug Fixes

- *(mcp)* The bridge dialled localhost while the server listened on 127.0.0.1 ([`96ea70e`](https://github.com/TyKolt/kremis/commit/96ea70eca67b6f451d01793d323af2597270dc80))

### Performance

- *(core)* A redb query opened a read transaction for every node it visited ([#82](https://github.com/TyKolt/kremis/issues/82)) ([`3af0525`](https://github.com/TyKolt/kremis/commit/3af0525bfac80a81142fa352d0143f8d38e5c486))

### Documentation

- *(site)* The hub had no way in from the documentation ([`ae6d568`](https://github.com/TyKolt/kremis/commit/ae6d56850484d32bcc68ca401fbe47a43bcf76b7))
- *(mcp)* The overview page still called the bridge Beta ([`0fdca16`](https://github.com/TyKolt/kremis/commit/0fdca16147da989d56d58ff0aff58e8799278670))

### Dependencies

- *(deps)* Bump the rust-all-updates group with 4 updates ([#74](https://github.com/TyKolt/kremis/issues/74)) ([`40a3040`](https://github.com/TyKolt/kremis/commit/40a3040bb1eadc263741c594ae0648975777fa0a))
- *(deps)* Bump the rust-all-updates group with 2 updates ([#77](https://github.com/TyKolt/kremis/issues/77)) ([`28dc734`](https://github.com/TyKolt/kremis/commit/28dc7347cf9109ab030e0aa43488156a74ec0ae3))
- *(deps)* Bump the rust-all-updates group with 4 updates ([#78](https://github.com/TyKolt/kremis/issues/78)) ([`60a6bbd`](https://github.com/TyKolt/kremis/commit/60a6bbdca211e7a6b1793caeaec8936d789e66fe))
- *(deps)* Bump the rust-all-updates group with 3 updates ([#79](https://github.com/TyKolt/kremis/issues/79)) ([`5dd00cf`](https://github.com/TyKolt/kremis/commit/5dd00cfff3e66e28300039161f669865b719ab05))
- *(deps)* Bump the rust-all-updates group with 3 updates ([#80](https://github.com/TyKolt/kremis/issues/80)) ([`9146949`](https://github.com/TyKolt/kremis/commit/914694966c6d9d3c9743fdad97b46d48dc7b37eb))
- *(deps)* Fix RUSTSEC-2026-0285 by bumping rustls to 0.23.45 ([`424b916`](https://github.com/TyKolt/kremis/commit/424b9162b2da7a37f6d721134c04a4b2f096c705))
- *(deps)* Bump the rust-all-updates group with 3 updates ([#81](https://github.com/TyKolt/kremis/issues/81)) ([`14c3279`](https://github.com/TyKolt/kremis/commit/14c3279df28bbcdb91f0562a741402b087593168))

### Miscellaneous

- *(claude)* The team-facing settings.json was the one file never published ([`e07dfcc`](https://github.com/TyKolt/kremis/commit/e07dfcc12303ed41e8a983e6efcde806d073f843))
- *(greptile)* The unwrap/expect/panic rule reached into test code ([`acf9bb3`](https://github.com/TyKolt/kremis/commit/acf9bb38a16dce44674882495de63e6750a06bda))

## [0.21.4] - 2026-08-05

### Bug Fixes

- *(mcp)* The traverse tool promised a depth ceiling the engine never had ([`21b7ab8`](https://github.com/TyKolt/kremis/commit/21b7ab8ed4cddc550141d4fa33d29bab41ef3802))

### Documentation

- Three stage examples described a graph the code cannot produce ([`b3ac5c6`](https://github.com/TyKolt/kremis/commit/b3ac5c677c97fa1fb871f6b5fc26ee1aa7c95bf4))

## [0.21.3] - 2026-08-05

### Bug Fixes

- *(core)* A single signal on redb paid for two fsyncs where one sufficed ([`b974738`](https://github.com/TyKolt/kremis/commit/b974738d68b1c561c032d79afc7856d3148cadbd))

### Documentation

- The quickstart quoted an image size from an older build ([`23b80e3`](https://github.com/TyKolt/kremis/commit/23b80e3f5e22410eb2839c4db379d6efb6238196))
- *(core)* The published crate had the weakest guarantees of the three ([`db53ecd`](https://github.com/TyKolt/kremis/commit/db53ecd95bb18143d0e0446c755361ac4860c51b))

## [0.21.2] - 2026-08-04

### Bug Fixes

- *(build)* Release and debug did not share the same arithmetic ([`9b962fa`](https://github.com/TyKolt/kremis/commit/9b962fa69fa1f8cbb23e63137bea2e92b24bb71e))

### Documentation

- Replace the honesty demo with a reproducible fabrication benchmark ([`1e52a45`](https://github.com/TyKolt/kremis/commit/1e52a45c77629d268c8dbd27a23c59aee656c81b))
- *(benchmark)* Add a long-horizon arm where a capable model does fabricate ([`a51ac79`](https://github.com/TyKolt/kremis/commit/a51ac7922a052ab7e7c7a80a8b846265a5fe42cf))
- *(benchmark)* Pace and resume the LLM sweep, so a quota cannot end a measurement ([`d3f0319`](https://github.com/TyKolt/kremis/commit/d3f031970e560025ddfc3c3132fc4fffde3ae221))
- *(benchmark)* A second model on a second vendor fabricates harder, not softer ([`cf6a1a6`](https://github.com/TyKolt/kremis/commit/cf6a1a66362a58c887a2160e4b872fd91f1fe856))
- *(benchmark)* Say plainly that kremis is not answering the same question ([`e3135ef`](https://github.com/TyKolt/kremis/commit/e3135ef6297f475175bdde95470777f09114d580))
- *(benchmark)* Replace the retired adversary with measured 2026 models ([`c27a154`](https://github.com/TyKolt/kremis/commit/c27a1540088dd6ae6756eb921de437fba1bcc7cf))
- *(benchmark)* Retire the collapsed 3B for a working local 4B ([`d7b2ae5`](https://github.com/TyKolt/kremis/commit/d7b2ae539eb76b42e943b49dcb28a6f250f39c87))
- *(benchmark)* Balance the model set to two local and two hosted ([`b835ba9`](https://github.com/TyKolt/kremis/commit/b835ba94a9f78991fa2c59d83b04cfe88d0821d0))
- *(benchmark)* Record the local model's behaviour at scale ([`7ae98b6`](https://github.com/TyKolt/kremis/commit/7ae98b62d7e8496fadab41bab14f70faab913d48))
- Repoint the Story badge to the live article ([`50bd437`](https://github.com/TyKolt/kremis/commit/50bd437152d368251900fb9a584c4b0378ccb704))
- *(assets)* The demo still showed the retired adversary ([`a179b21`](https://github.com/TyKolt/kremis/commit/a179b21b3ff3fdd9edda66645470e870c741ff37))
- *(mcp)* The protocol line still claimed rmcp 2.1 ([`96a34be`](https://github.com/TyKolt/kremis/commit/96a34be1c1a04688b546dfec4184842f62ab2942))
- *(brand)* The site ran on Mintlify's starter green ([`16ce606`](https://github.com/TyKolt/kremis/commit/16ce6068c20eba30f699651e8dd3a26e471c713d))

### Dependencies

- *(deps)* Bump the rust-all-updates group with 5 updates ([#71](https://github.com/TyKolt/kremis/issues/71)) ([`f080640`](https://github.com/TyKolt/kremis/commit/f08064002949d7abad3eb563de602529b6108917))
- *(deps)* Bump the rust-all-updates group with 3 updates ([#72](https://github.com/TyKolt/kremis/issues/72)) ([`b33fcb4`](https://github.com/TyKolt/kremis/commit/b33fcb4230cdf2007efb59df0d058c48ff44f5b0))
- *(deps)* Bump the rust-all-updates group with 3 updates ([#73](https://github.com/TyKolt/kremis/issues/73)) ([`4fdf216`](https://github.com/TyKolt/kremis/commit/4fdf2163fd7a7a1c255e4974c6cacd7036dbb5df))

### Miscellaneous

- The repo now agrees with its own Directory Policy ([`d49c9d6`](https://github.com/TyKolt/kremis/commit/d49c9d6fde4c2093bee997babcdafd02fb21590a))
- *(ci)* Benchmark.yml caches like ci.yml does ([`978aa95`](https://github.com/TyKolt/kremis/commit/978aa955f680fe9ab8ead48f7fc980f3fb79a74f))
- *(cargo)* The binaries were publishable to crates.io ([`0cde0b5`](https://github.com/TyKolt/kremis/commit/0cde0b53eb42342e0c30151429fae83db5dc40d6))
- *(dist)* Shipped binaries carried optimisation nobody asked CI to pay for ([`732fe94`](https://github.com/TyKolt/kremis/commit/732fe940c96c4b1849f5d20aaeb499336a5971ac))

## [0.21.1] - 2026-07-14

### Features

- *(core)* Expose the reverse entity mapping (NodeId -> EntityId) ([`196daff`](https://github.com/TyKolt/kremis/commit/196daff20151c2a712432c70c8803c61368218f6))

### Performance

- *(core)* Build certificate evidence by lookup, not by materializing the graph ([`4d21721`](https://github.com/TyKolt/kremis/commit/4d217216f84fcc186f607e644c302e8dc08e7cdf))

### Dependencies

- *(deps)* Bump the rust-all-updates group with 2 updates ([`b9f3b89`](https://github.com/TyKolt/kremis/commit/b9f3b89054fdb59c48f031426c5cef48e0464b0f))
- *(deps)* Bump anyhow 1.0.102 -> 1.0.103 (RUSTSEC-2026-0190) ([`b71d307`](https://github.com/TyKolt/kremis/commit/b71d307fb73c3ca547e6020ee9ce9cec0b24f8bc))
- *(deps)* Bump rmcp from 1.8.0 to 2.1.0 in the rust-all-updates group ([#66](https://github.com/TyKolt/kremis/issues/66)) ([`b2f7421`](https://github.com/TyKolt/kremis/commit/b2f74213c3f3498e6afd61453c3dee288bfc8ca7))
- *(deps)* Bump crossbeam-epoch 0.9.18 -> 0.9.20 (RUSTSEC-2026-0204) ([#68](https://github.com/TyKolt/kremis/issues/68)) ([`4688641`](https://github.com/TyKolt/kremis/commit/4688641fc7b79bde771742ee18b08d60121a06e1))
- *(deps)* Bump the rust-all-updates group with 2 updates ([#69](https://github.com/TyKolt/kremis/issues/69)) ([`aaefe62`](https://github.com/TyKolt/kremis/commit/aaefe626e650f18bf522270d1a583e7836430933))

## [0.20.0] - 2026-06-29

### Bug Fixes

- [**breaking**] Mark KremisError as non_exhaustive for downstream forward-compat ([`54f972b`](https://github.com/TyKolt/kremis/commit/54f972ba4414fcef0a49b5aceacda94d12ad0e2d))

## [0.19.5] - 2026-06-23

### Bug Fixes

- *(deps)* Bump quinn-proto to 0.11.15 (RUSTSEC-2026-0185) ([`e2f2525`](https://github.com/TyKolt/kremis/commit/e2f25252e1930f2375358a2515c2f619c99190da))

### Dependencies

- *(deps)* Bump the rust-all-updates group with 2 updates ([#55](https://github.com/TyKolt/kremis/issues/55)) ([`f56353e`](https://github.com/TyKolt/kremis/commit/f56353ed0d3eb8599c0b723910eaa70636fa9953))

## [0.19.4] - 2026-06-22

### Bug Fixes

- *(cli)* Report real cause when redb database cannot be opened ([`40638ba`](https://github.com/TyKolt/kremis/commit/40638bafd97911ef2d07358cb4b2de6dc8c74832))

## [0.19.3] - 2026-06-14

### Bug Fixes

- *(core)* Cap distinct properties per node to prevent slow DoS ([`590b988`](https://github.com/TyKolt/kremis/commit/590b9882192f0ba4486720e4031814f991ef20cf))

## [0.19.2] - 2026-06-13

### Bug Fixes

- *(api)* Graceful shutdown drains in-flight requests on SIGTERM/Ctrl+C ([`97369dc`](https://github.com/TyKolt/kremis/commit/97369dcc3677f7b7e6f54ff5bd150124e254fb29))

### Security

- *(lint)* Deny clippy::expect_used in production code ([`20614e7`](https://github.com/TyKolt/kremis/commit/20614e7e82ebb0cec2fbc790b7910fd8f38ee272))

### Miscellaneous

- Move community health files to .github/ to declutter root ([`6f9bf49`](https://github.com/TyKolt/kremis/commit/6f9bf49413b3b1c7bbb6a261fdf18c75863404bf))

## [0.19.1] - 2026-06-10

### Bug Fixes

- *(ingest)* Reject control characters in signal attribute and value ([`ed2effd`](https://github.com/TyKolt/kremis/commit/ed2effd356a9552ab0b5e6ee5b14c176e2a1feb9))

### Documentation

- Drop pre-release 'design specification' banners now that /certify ships in v0.19.0 ([`130a246`](https://github.com/TyKolt/kremis/commit/130a246257a19fbd83100ed77a43256bd7679520))
- Correct stale rmcp version in MCP overview (0.15 -> 1.7) ([`7fa2e56`](https://github.com/TyKolt/kremis/commit/7fa2e56fb084969f974a65b89a502186a1a146fc))

## [0.19.0] - 2026-06-02

### Features

- *(certify)* Add Proof-Carrying Knowledge — Verifiable Query Certificate ([`d0fdd91`](https://github.com/TyKolt/kremis/commit/d0fdd91e36948eb878027dee33adfe62baccbf88))

### Refactoring

- *(certify)* Reject non-certifiable Properties queries and align docs ([`14a9995`](https://github.com/TyKolt/kremis/commit/14a9995fcb415ac10d134bf3343361fac79841e2))

### Documentation

- *(mcp)* Note kremis-mcp binary now ships in release tarball ([`82bd072`](https://github.com/TyKolt/kremis/commit/82bd0725ee81ee968f0f36cc7f0e7f505dac4f69))
- Document /certify endpoint and align MCP tool references ([`78d06f6`](https://github.com/TyKolt/kremis/commit/78d06f64cb0069f9aeebf629d71acf707d7272d6))
- Add "The Name" page explaining Kremis pronunciation and origin ([`5a93828`](https://github.com/TyKolt/kremis/commit/5a93828f01e2cd5ca59d83d0accc1ad059495785))
- Add missing health.mdx row to CONTRIBUTING version-bump table ([`56daa19`](https://github.com/TyKolt/kremis/commit/56daa196625243a2ca5e6c7218d0ee7311318a2d))
- Add health.mdx to PR template version-bump checklist ([`ec5da70`](https://github.com/TyKolt/kremis/commit/ec5da70304591244da110af20e7e5c8cc08ef643))
- Add note on API key auth disabled warning in quickstart ([`b574025`](https://github.com/TyKolt/kremis/commit/b57402590e81fd5f76e32ac230fc67643155ecfd))

### Dependencies

- *(deps)* Bump the rust-all-updates group with 2 updates ([#48](https://github.com/TyKolt/kremis/issues/48)) ([`60038d0`](https://github.com/TyKolt/kremis/commit/60038d0682f471765fe979ed17be4fe31e9bdcd9))
- *(deps)* Bump rmcp from 1.6.0 to 1.7.0 in the rust-all-updates group ([#49](https://github.com/TyKolt/kremis/issues/49)) ([`87de264`](https://github.com/TyKolt/kremis/commit/87de26459179c5bbafd1a60e15076df86c2a8b53))
- *(deps)* Bump the rust-all-updates group with 2 updates ([#50](https://github.com/TyKolt/kremis/issues/50)) ([`45ea45b`](https://github.com/TyKolt/kremis/commit/45ea45b5d54bf86833abac44d2310b4733d84cb8))
- *(deps)* Bump the rust-all-updates group with 2 updates ([#51](https://github.com/TyKolt/kremis/issues/51)) ([`7364cf2`](https://github.com/TyKolt/kremis/commit/7364cf252841b0a3bd5299a51aa805ad93b9b90a))

## [0.18.1] - 2026-05-10

### Bug Fixes

- *(release)* Include kremis-mcp binary in release artifacts ([`dbf3356`](https://github.com/TyKolt/kremis/commit/dbf3356a4ee2772d8fef829035bf7192d99c4ac8))

## [0.18.0] - 2026-05-09

### Features

- *(docker)* Boot MCP stdio bridge as the default entrypoint ([`0dd44ba`](https://github.com/TyKolt/kremis/commit/0dd44bac17e8e7340f306cb781cc99407682b85a))

### Documentation

- Add dev.to story badge to README ([`2f8b57e`](https://github.com/TyKolt/kremis/commit/2f8b57e08039e89456a8083b4ed6597b7704f604))
- Reposition MCP-first with new tagline and why-kremis page ([`6add364`](https://github.com/TyKolt/kremis/commit/6add364c6110b2229926d9d5839b8eb512645283))

### Dependencies

- Bump rust-minor-patch group (redb, tokio, blake3) ([#39](https://github.com/TyKolt/kremis/issues/39)) ([`77a701d`](https://github.com/TyKolt/kremis/commit/77a701d5f89cf5b950444ed9f4f5560ba90020b3))
- *(deps)* Bump tokio in the rust-minor-patch group ([#41](https://github.com/TyKolt/kremis/issues/41)) ([`4090a9f`](https://github.com/TyKolt/kremis/commit/4090a9f301f9bb231289331be4a8818e6974bbc4))
- *(deps)* Bump rand from 0.9.2 to 0.9.4 ([#42](https://github.com/TyKolt/kremis/issues/42)) ([`94921fa`](https://github.com/TyKolt/kremis/commit/94921fa89825a3759da432c500219876a511ee20))
- *(security)* Bump rustls-webpki to 0.103.12 ([`c355076`](https://github.com/TyKolt/kremis/commit/c35507635bddcf371a72a53ffa8b904a1c101479))
- *(deps)* Bump blake3 in the rust-minor-patch group ([#46](https://github.com/TyKolt/kremis/issues/46)) ([`7705b5a`](https://github.com/TyKolt/kremis/commit/7705b5a9b340842aaf69ffd66677363e876c92ae))
- *(deps)* Bump the rust-all-updates group with 2 updates ([#47](https://github.com/TyKolt/kremis/issues/47)) ([`fc9a64f`](https://github.com/TyKolt/kremis/commit/fc9a64f57e5c69cc3bad365f8b6da6588e03491b))

### Miscellaneous

- Upgrade workspace resolver from 2 to 3 for edition 2024 compliance ([`2f7427b`](https://github.com/TyKolt/kremis/commit/2f7427b2dac098ddcbed4cf8694ba603787fdf71))
- Publish kremis-core to crates.io, add badge and metadata ([`d043684`](https://github.com/TyKolt/kremis/commit/d043684f694bac27ce947addeb8148e9f9618ff3))
- Add crates.io publish job to release workflow ([`b72e7d1`](https://github.com/TyKolt/kremis/commit/b72e7d11f110cd0c859435f99b2f819ec9abd81d))
- Update dependencies (fix rustls-webpki CVE, unyan js-sys/wasm-bindgen) ([`d710399`](https://github.com/TyKolt/kremis/commit/d7103996c4b67dfefe77273c39bcde76dd38e3b4))
- Add DISABLE_TELEMETRY, Grep/Glob allow in Claude Code settings ([`b32c696`](https://github.com/TyKolt/kremis/commit/b32c6967b90935567cf35dabd9b5f1b7960fc6db))
- Update major deps (rmcp 1.5, redb 4, schemars 1, axum-test 20, toml 1, reqwest 0.13) ([`3f922cb`](https://github.com/TyKolt/kremis/commit/3f922cb523cd735eef252d3717492bf9dbd6aefd))

## [0.17.8] - 2026-04-01

### Bug Fixes

- Resolve CLI query dispatch and UX issues (C1, C2, W1, W4, W5) ([`1dbe7bc`](https://github.com/TyKolt/kremis/commit/1dbe7bc699a5c0d5b301ca7e24d56f16b5b37a3e))

## [0.17.7] - 2026-03-31

### Bug Fixes

- Align OpenAPI depth minimum with runtime semantics ([#35](https://github.com/TyKolt/kremis/issues/35)) ([`f24ca3e`](https://github.com/TyKolt/kremis/commit/f24ca3ed72591d63a95ba4381040c3ce075183ba))

## [0.17.6] - 2026-03-31

### Bug Fixes

- Accept UTF-8 BOM in CLI ingest JSON files ([#36](https://github.com/TyKolt/kremis/issues/36)) ([`9b69c62`](https://github.com/TyKolt/kremis/commit/9b69c62d143030a8c03c68d89cc5d1fe20f03e70))

## [0.17.5] - 2026-03-31

### Bug Fixes

- Reject CLI intersect queries with fewer than 2 nodes ([#37](https://github.com/TyKolt/kremis/issues/37)) ([`186afb2`](https://github.com/TyKolt/kremis/commit/186afb26007b0bed96245be444e04ca9c8c58726))

### Documentation

- Update community health files and GitHub templates to 2026 best practices ([`0518aa9`](https://github.com/TyKolt/kremis/commit/0518aa9ca90b4d7fb82606bae9e6781cbe0be382))

## [0.17.4] - 2026-03-30

### Bug Fixes

- Reject CLI traversal depth over limit instead of silent clamp ([#34](https://github.com/TyKolt/kremis/issues/34)) ([`fdc7a4d`](https://github.com/TyKolt/kremis/commit/fdc7a4d2080c4c7337c134ccf5a97718556214bd))

## [0.17.3] - 2026-03-30

### Bug Fixes

- Reject intersect queries with fewer than 2 nodes ([#33](https://github.com/TyKolt/kremis/issues/33)) ([`449a27c`](https://github.com/TyKolt/kremis/commit/449a27c2fd12f5cd38a8b69adad6b4bb6b6588fc))

### Documentation

- Mark project status as alpha ([`f41b6d1`](https://github.com/TyKolt/kremis/commit/f41b6d1f75aa3eada1c146387aa72d32e104c4c7))

## [0.17.2] - 2026-03-26

### Bug Fixes

- Add visit budget to strongest_path DFS to prevent exponential blowup ([#25](https://github.com/TyKolt/kremis/issues/25)) ([`6cd9a4a`](https://github.com/TyKolt/kremis/commit/6cd9a4a05e9f84c9a92ca4f233b125418db08849))

## [0.17.1] - 2026-03-26

### Bug Fixes

- From<SerializableGraph> silently discards dangling edges without diagnostics ([#28](https://github.com/TyKolt/kremis/issues/28)) ([`c4bf707`](https://github.com/TyKolt/kremis/commit/c4bf707156970339a95c3becfd464e5701cf2b0b))

## [0.17.0] - 2026-03-25

### Features

- Add --strict flag to ingest text mode ([#29](https://github.com/TyKolt/kremis/issues/29)) ([`b3c15d2`](https://github.com/TyKolt/kremis/commit/b3c15d2d399db8f17d427f2d5ccafba4daaa5b0e))

## [0.16.10] - 2026-03-25

### Bug Fixes

- Properties query returns found:true for existing node without properties ([#27](https://github.com/TyKolt/kremis/issues/27)) ([`ad6c237`](https://github.com/TyKolt/kremis/commit/ad6c23767de52d714288a6ad626dd880c82af9ea))

## [0.16.9] - 2026-03-25

### Bug Fixes

- Exempt /health from rate limiter ([#26](https://github.com/TyKolt/kremis/issues/26)) ([`cb449ba`](https://github.com/TyKolt/kremis/commit/cb449baa665dd016d3b24e7dbf094682238f7ea2))

### Dependencies

- *(deps)* Bump proptest in the rust-minor-patch group ([#32](https://github.com/TyKolt/kremis/issues/32)) ([`5c534c2`](https://github.com/TyKolt/kremis/commit/5c534c2050d097a76c2df338fd929ed70a7ea56b))

### Miscellaneous

- Update GitHub Actions to v6 (Node.js 24) ([`d86ec3c`](https://github.com/TyKolt/kremis/commit/d86ec3c64b8080134a2589164cb7061dd8ed2b0c))
- Fix actions/cache to v5 and download-artifact to v7 ([`b705693`](https://github.com/TyKolt/kremis/commit/b7056933f9044a9c34fb3935a3e762954235921f))
- Allow major updates for GitHub Actions in Dependabot ([`04b6945`](https://github.com/TyKolt/kremis/commit/04b6945deda0212c11dffd95e4395865a7e92823))

## [0.16.8] - 2026-03-25

### Bug Fixes

- Respect --json-mode flag on ingest command ([`31f939a`](https://github.com/TyKolt/kremis/commit/31f939aa758ffed8ae7f27cbd7743ab79558d471))

### Refactoring

- Remove dead code, extract helpers, deduplicate GraphStore ([`923982a`](https://github.com/TyKolt/kremis/commit/923982a90a507edb7b7c5075b4a881cf14c6358b))

### Documentation

- Fix stale GraphStore method count in architecture.mdx ([`57ad733`](https://github.com/TyKolt/kremis/commit/57ad733640c0a1dbc247d4e653f81c493b89a619))

## [0.16.7] - 2026-03-21

### Bug Fixes

- Resolve 7 bugs in core, CLI, and MCP bridge ([`5f46892`](https://github.com/TyKolt/kremis/commit/5f4689278e5e53452b7347bcca19b4e53896821f))

### Documentation

- Fix 10 stale values in API/MCP docs post v0.16.2–v0.16.6 ([`5926419`](https://github.com/TyKolt/kremis/commit/5926419ce40a6804c375b8e4ff49e28557291294))
- Update query-path algorithm and add import size limit note ([`618ce57`](https://github.com/TyKolt/kremis/commit/618ce578a380ee7bd2d5f4a4f71f71506d97bdc1))
- Fix query-path algorithm description stale after v0.16.5 ([`193705c`](https://github.com/TyKolt/kremis/commit/193705c92122522338ec0458fe50d39455d10379))

### Security

- Update rustls-webpki 0.103.9 → 0.103.10 (RUSTSEC-2026-0049) ([`8436bf3`](https://github.com/TyKolt/kremis/commit/8436bf31d852328b5052078ff3e03646c48e5424))

## [0.16.6] - 2026-03-20

### Bug Fixes

- Detect hash collision and deserialization errors in redb property buckets ([`bc883e4`](https://github.com/TyKolt/kremis/commit/bc883e489d9e08d65237a482bf3719cc27d64eb5))

## [0.16.5] - 2026-03-20

### Bug Fixes

- Strongest_path now correctly prefers stronger multi-hop paths ([`0e6ad60`](https://github.com/TyKolt/kremis/commit/0e6ad60d78b129f925757d15988419fd7c335977))

## [0.16.4] - 2026-03-20

### Bug Fixes

- Bound properties payload size before deserialization in import_canonical ([`72a362f`](https://github.com/TyKolt/kremis/commit/72a362f8a13c44706a0ab11a51dbb347d9cf2aa8))

## [0.16.3] - 2026-03-20

### Bug Fixes

- Propagate backend query failures correctly in HTTP and MCP layers ([`ec96971`](https://github.com/TyKolt/kremis/commit/ec9697107a36df02a5c3a3a7e30a870be3328fc2))

### Documentation

- Use version placeholder x.y.z in bug_report.yml ([`1e7e0ae`](https://github.com/TyKolt/kremis/commit/1e7e0aee86e8397d7f1017a4f8f6e25ccf9f94e6))

## [0.16.2] - 2026-03-19

### Bug Fixes

- Clamp next_node_id in from_canonical to prevent node ID collision ([`5e67986`](https://github.com/TyKolt/kremis/commit/5e679866ebbdfb22f1edbb99a5d34a4877e0134a))

### Dependencies

- *(deps)* Bump the rust-minor-patch group with 3 updates ([#19](https://github.com/TyKolt/kremis/issues/19)) ([`31f3426`](https://github.com/TyKolt/kremis/commit/31f342698b58d5e55c2d0cb343407bc88cd62278))

### Miscellaneous

- Add issue templates, PR template, and security policy ([`9bcedb9`](https://github.com/TyKolt/kremis/commit/9bcedb958110dc9ade1c9667e0b538ca59a659a2))

## [0.16.1] - 2026-03-14

### Bug Fixes

- Enforce consistent missing-node semantics for increment_edge ([`05a2f27`](https://github.com/TyKolt/kremis/commit/05a2f27ff81717d7de8f38a2130691aae7e28d0c))

## [0.16.0] - 2026-03-13

### Bug Fixes

- Propagate storage errors from Session instead of silencing them ([`51473d8`](https://github.com/TyKolt/kremis/commit/51473d81fa3e706e0f4528c4e20dbe9b1eea1e06))

## [0.15.3] - 2026-03-13

### Bug Fixes

- Enforce set semantics for duplicate (attribute, value) properties ([`8259541`](https://github.com/TyKolt/kremis/commit/8259541d8aeba4feceacfc0fa6acb2d1ad661c32))

### Miscellaneous

- Update Cargo.lock to v0.15.2 and fix README paragraph order ([`8f52164`](https://github.com/TyKolt/kremis/commit/8f52164e840babeb426abb6d2e40b713b625e2d9))

## [0.15.2] - 2026-03-13

### Bug Fixes

- Resolve CLI/config inconsistencies in json_mode, CORS origins, and error handling ([`1b0ae3c`](https://github.com/TyKolt/kremis/commit/1b0ae3c50bd4328f59769fd51167c848fcb827e8))

### Documentation

- Align OpenAPI health version with v0.15.1 ([`f6119f2`](https://github.com/TyKolt/kremis/commit/f6119f24194c2d2cb17b08f61e9d93c351c3bef1))
- Add collapsible table of contents to README ([`9a4c8a7`](https://github.com/TyKolt/kremis/commit/9a4c8a7c17b12e8f4ab77579081fbb876f5904f1))

### Miscellaneous

- Replace CodeRabbit with Greptile for AI code review ([`a588f93`](https://github.com/TyKolt/kremis/commit/a588f932e63269558077602afd2fc4805e276c15))
- Add CONTRIBUTING.md as Greptile custom context file reference ([`cd2e14a`](https://github.com/TyKolt/kremis/commit/cd2e14a9dcf8679b29fdc2f099de45d5f8753c9c))
- Add animated honesty demo SVG to README ([`73b8370`](https://github.com/TyKolt/kremis/commit/73b8370e5ecca069e36605eb4d776efddec2a778))

## [0.15.1] - 2026-03-10

### Bug Fixes

- *(mcp)* Align kremis_retract with HTTP retract contract, add MCP bridge tests ([`dbba8e0`](https://github.com/TyKolt/kremis/commit/dbba8e0a5e3c1bf688845c0641108add2eb435b8))

### Documentation

- Fix CLI overview, hash examples, and CONTRIBUTING version bump table ([`ae5bffa`](https://github.com/TyKolt/kremis/commit/ae5bffaf6df1506c54da4c17b7b773a0b9ea187c))
- Fix stage command link in CLI overview (use anchor /cli/status#stage) ([`6be822d`](https://github.com/TyKolt/kremis/commit/6be822d62e1fda643f9ab0acda44b810716a65c9))
- Use present tense in signal-batch.mdx (remove future 'will') ([`3a5cc29`](https://github.com/TyKolt/kremis/commit/3a5cc29ed70d49553ed6b291af451676ca8bd917))

### Miscellaneous

- *(deps)* Update redb 3.1.0→3.1.1, tokio 1.49.0→1.50.0 ([`f4e5459`](https://github.com/TyKolt/kremis/commit/f4e54593a2f03fa634e9950493be4f6d428b3ed3))
- Add CodeRabbit AI code review configuration ([`6e9110d`](https://github.com/TyKolt/kremis/commit/6e9110d22044556536824955ee2aadb42e3e22af))
- *(deps)* Patch quinn-proto 0.11.13→0.11.14, update wasm-bindgen/js-sys ([`b1c3cc8`](https://github.com/TyKolt/kremis/commit/b1c3cc84cfb840c2e8e4e008ba5ebbb0d5814572))

## [0.15.0] - 2026-03-08

### Features

- Add --from-stdin flag to kremis ingest (v0.15.0) ([`d31cd3a`](https://github.com/TyKolt/kremis/commit/d31cd3a04008f67b595af2e545cecef120244c3f))

### Documentation

- Fix MSRV badge and Quick Start text from 1.85 to 1.89 ([`9d06bb7`](https://github.com/TyKolt/kremis/commit/9d06bb7488ec26a33216d65609c50dd4e1ea5563))
- Fix MSRV in CONTRIBUTING.md and quickstart.mdx from 1.85 to 1.89 ([`21b3e22`](https://github.com/TyKolt/kremis/commit/21b3e22e97efe74781cdaa24f1db7e59dc1ce2ef))
- Fix MSRV in installation.mdx from 1.85 to 1.89 ([`c39fede`](https://github.com/TyKolt/kremis/commit/c39fede523fb1a77543d6a52f5676439f54d5bb6))
- Add design philosophy page ([`9db4d85`](https://github.com/TyKolt/kremis/commit/9db4d85628e4d5ab0c148eb151cc81c281cf736d))
- Align Precision law wording with grounding field value ([`e3ee921`](https://github.com/TyKolt/kremis/commit/e3ee921d0ca356db077bde9bd55a81c13d8df50f))
- Add CODE_OF_CONDUCT ([`0f96e56`](https://github.com/TyKolt/kremis/commit/0f96e560148871bd8d9b7853a52e2fb2fc021955))
- Add Kremis project name to CODE_OF_CONDUCT ([`825f254`](https://github.com/TyKolt/kremis/commit/825f2541324155f9bfecddfb535aa8960a537e23))
- Document --from-stdin flag in kremis ingest CLI reference ([`f147524`](https://github.com/TyKolt/kremis/commit/f1475243b065be474037371ecc8508b26b45d18a))

## [0.14.3] - 2026-03-07

### Bug Fixes

- Remove user-derived Vec::with_capacity to satisfy CodeQL CWE-770 — v0.14.3 ([`e3d00b6`](https://github.com/TyKolt/kremis/commit/e3d00b6c4e97c1713ca033292db039dd4b329808))

## [0.14.2] - 2026-03-07

### Bug Fixes

- Bound Vec::with_capacity to MAX_SEQUENCE_LENGTH (CWE-770) — v0.14.2 ([`e70f727`](https://github.com/TyKolt/kremis/commit/e70f7274939019406cbe082dc8ebbbf0f24f408b))

## [0.14.1] - 2026-03-06

### Bug Fixes

- Guard POST /signals against uncontrolled allocation (CWE-770) — v0.14.1 ([`56801cd`](https://github.com/TyKolt/kremis/commit/56801cddfb81f1a55ce36d74937ff172accb9e32))

## [0.14.0] - 2026-03-06

### Features

- Add POST /signals batch ingest endpoint — creates edges via HTTP (v0.14.0) ([`36abd70`](https://github.com/TyKolt/kremis/commit/36abd703b215fb67653e2f0503060a7cc7705052))

### Documentation

- Update CHANGELOG — close [Unreleased] → [0.13.1] ([`50e7641`](https://github.com/TyKolt/kremis/commit/50e7641814d6507fa28885f2c9d3ee780ef61bf8))

### Miscellaneous

- Add Ko-fi sponsor button via FUNDING.yml ([`387add5`](https://github.com/TyKolt/kremis/commit/387add584f1caaddd7609c44470601ecfdd06074))

## [0.13.1] - 2026-03-04

### Bug Fixes

- Redirect tracing logs to stderr, suppress banner in --json-mode (v0.13.1) ([`8db6eb0`](https://github.com/TyKolt/kremis/commit/8db6eb05868cb75afbdc9f8823958173262fc2a7))

### Documentation

- Add missing env vars to installation and mcp/setup pages ([`118f612`](https://github.com/TyKolt/kremis/commit/118f6123d3d2d9dbf6cfcb2a7bc763b4f44098c4))

## [0.13.0] - 2026-03-03

### Features

- Add AppConfig TOML-based configuration system, v0.12.0 ([`ff6e827`](https://github.com/TyKolt/kremis/commit/ff6e8272f377fdbd20f0692591dac1ad02d4c375))
- Add config provenance log (ConfigReport), v0.13.0 ([`ae18428`](https://github.com/TyKolt/kremis/commit/ae18428cad0462d06a14b9f879c65c4973500df5))

### Dependencies

- *(deps)* Bump tempfile in the rust-minor-patch group ([#6](https://github.com/TyKolt/kremis/issues/6)) ([`fe9ddf6`](https://github.com/TyKolt/kremis/commit/fe9ddf6805bfcb8af448d8ec28ef41d4c9aca4da))

### Miscellaneous

- Rename kremis.toml → kremis.example.toml, gitignore local config ([`9ae2e9c`](https://github.com/TyKolt/kremis/commit/9ae2e9c0db882dc2271b295f9fcaf82f0b08c9d6))
- Update tempfile 3.25.0 → 3.26.0, remove stale wasm transitive deps ([`d057e78`](https://github.com/TyKolt/kremis/commit/d057e786ae4d92f7579d811d4175ecbdf5f6efc6))

## [0.11.0] - 2026-03-01

### Features

- Add top_k to TraverseFiltered, v0.11.0 ([`37f083d`](https://github.com/TyKolt/kremis/commit/37f083dc110a7ce6e05e5fd0c196d9edc4eaa35b))

## [0.10.0] - 2026-02-28

### Features

- Structured JSON logging (KREMIS_LOG_FORMAT=json), v0.10.0 ([`f2895c5`](https://github.com/TyKolt/kremis/commit/f2895c5f74cfbd3b82547b557373d5037ebb9d2d))

### Documentation

- Update README MCP tool count 7 → 9 (kremis_retract, kremis_hash) ([`fb45f5a`](https://github.com/TyKolt/kremis/commit/fb45f5a62dd380ae2f533c0e0919fedd8acabe8a))
- Fix stale version examples in health.mdx and openapi.yml ([`5c60794`](https://github.com/TyKolt/kremis/commit/5c60794c34fc3e46378ba0ec78295b4febb108ec))

## [0.9.0] - 2026-02-27

### Features

- MCP parity — kremis_retract + kremis_hash tools, v0.9.0 ([`e265e69`](https://github.com/TyKolt/kremis/commit/e265e69d8b358f5dcc11ffef398bda55b70dfdbb))

### Documentation

- Docs: fix stale example values and cross-page inconsistency                                                                                                                                                                          - openapi.yml: update GET /health example response version 0.5.0 -> 0.8.0                                                   (inline example and HealthResponse schema example were not updated on release)                                          - query-traverse.mdx: align min_weight example with stable edge threshold (5 -> 10)                                         and add Tip linking to Developmental Stages for semantic context                                                        - cli/query.mdx: same alignment (--min-weight 5 -> 10)
  Co-Authored-By: Claude Sonnet 4.6 <noreply@anthropic.com> ([`be692dc`](https://github.com/TyKolt/kremis/commit/be692dc4dc432aeb02b8291d0a922114f2c88432))

## [0.8.0] - 2026-02-26

### Features

- Add decrement_edge + POST /signal/retract for edge invalidation ([`e579c97`](https://github.com/TyKolt/kremis/commit/e579c970335b557cfb71b509c76d06ccb0ad2092))

### Documentation

- Add CHANGELOG.md with git-cliff and update release workflow ([`da5b949`](https://github.com/TyKolt/kremis/commit/da5b94906f0f8d7c9efa398a329e61ea6bab1b86))

## [0.7.0] - 2026-02-26

### Features

- Add GET /hash (BLAKE3), GET /metrics (Prometheus), bench-compile CI ([`17ce060`](https://github.com/TyKolt/kremis/commit/17ce060b6ade75beda572900eed26405988c5a12))

### Miscellaneous

- *(ci)* Pin @redocly/cli@2 and cache npm in OpenAPI Lint job ([`4bb67c2`](https://github.com/TyKolt/kremis/commit/4bb67c298472715d32cffe49734ab58d1d55b3ea))

## [0.6.1] - 2026-02-25

### Bug Fixes

- Replace DefaultHasher with stable FNV-1a for PROPERTIES table key ([`8294454`](https://github.com/TyKolt/kremis/commit/82944546343bdb0902712aa77e1b2e327a0343b7))

## [0.6.0] - 2026-02-24

### Features

- Add batch ingest to RedbGraph for O(1) transaction overhead ([`c5ceae5`](https://github.com/TyKolt/kremis/commit/c5ceae54e4a9826720ae148c228ebefa3df6936f))

### Documentation

- Add honesty demo script and README section ([`0a72768`](https://github.com/TyKolt/kremis/commit/0a7276831561a637f838e6c0e73a3d657f270b7d))
- Add merge authority section and sanitize config files ([`da0de66`](https://github.com/TyKolt/kremis/commit/da0de6670cd3f31b47616c7f63970e6e7b317fe2))

### Miscellaneous

- Add Claude Code project settings ([`2ac299a`](https://github.com/TyKolt/kremis/commit/2ac299abe77b45617c0f98adef7ec52e2e5b16e6))
- *(deps)* Update Rust dependencies ([`29c4801`](https://github.com/TyKolt/kremis/commit/29c48017621f74a0085cd9eb5180a70ddd5d5983))

## [0.5.0] - 2026-02-21

### Features

- Add diagnostic field to QueryResponse (Honesty Protocol) ([`7712eab`](https://github.com/TyKolt/kremis/commit/7712eab003d5b8010d74a729f8fbe7631ae23ad6))

### Documentation

- Add OpenAPI 3.1.0 spec and CI lint job ([`94289e4`](https://github.com/TyKolt/kremis/commit/94289e4e3693cfb42f5aec1c974daf67e0bc5c5b))
- Update QueryResponse convention in CONTRIBUTING.md ([`7ceb063`](https://github.com/TyKolt/kremis/commit/7ceb063060d862192fcf1833ff400f2f35bb3eb8))

### Miscellaneous

- Update Cargo.lock to version 0.4.0 ([`94aa596`](https://github.com/TyKolt/kremis/commit/94aa5963b85b02086475d836d2d2b8b29ebdae07))

## [0.4.0] - 2026-02-19

### Features

- Add grounding field to QueryResponse (Honesty Protocol) ([`2cc5388`](https://github.com/TyKolt/kremis/commit/2cc5388f9a2820f2ddf15e36b1e9ccef5296686d))

### Bug Fixes

- Init --force now properly resets database, improve README quickstart flow ([`adf13fe`](https://github.com/TyKolt/kremis/commit/adf13fe795a73456f91f3e500632bf2c62e03053))

### Documentation

- Add sample data and Try It quickstart section ([`f474987`](https://github.com/TyKolt/kremis/commit/f474987a4dee7e4491a977ecfa2293cfc735add4))
- Add CONTRIBUTING.md and fix README inaccuracies ([`4fa0ca6`](https://github.com/TyKolt/kremis/commit/4fa0ca62f047a894a00e20c78d603df7399d8f32))
- Remove private dev-docs references from CONTRIBUTING.md ([`7dbed05`](https://github.com/TyKolt/kremis/commit/7dbed05e157230305363d90ec27328a145ee97df))
- Migrate documentation to Mintlify MDX format ([`ec45858`](https://github.com/TyKolt/kremis/commit/ec45858f3760827081ee8c8fe5319f3daa64b810))
- Add Mintlify docs badge to README ([`c84815e`](https://github.com/TyKolt/kremis/commit/c84815e819aaf5226ddc1354dc7ab193f201db9e))
- Add grounding field to all query response examples ([`97217ce`](https://github.com/TyKolt/kremis/commit/97217ce0ad99c7c70290fb3617a08b4f80501c5f))

### Dependencies

- Update clap 4.5.59, tempfile 3.25.0 ([`35f4ada`](https://github.com/TyKolt/kremis/commit/35f4ada3ffddefb3d799dd3627f23ff1d188be55))

### Miscellaneous

- Align v0.3.0 references and centralize workspace deps ([`7b08e64`](https://github.com/TyKolt/kremis/commit/7b08e64608b7b0a4a332a14fd86fb69779dc7b03))
- Remove deleted labels from dependabot config ([`408c011`](https://github.com/TyKolt/kremis/commit/408c011250d3694c64e1002fd9edc36ed5170fac))
- Remove private doc references from codebase, update docs config ([`318a40a`](https://github.com/TyKolt/kremis/commit/318a40abf571d5e12e3bfa0da6fbe62f00dab242))
- Migrate alias from M2Dr3g0n to TyKolt ([`dd0de12`](https://github.com/TyKolt/kremis/commit/dd0de125df170d6e9e2adc9e17e1051d0d422050))
- Add brand identity — logo, favicon, OG image ([`28cc022`](https://github.com/TyKolt/kremis/commit/28cc02242c7dfe4a441594760fee96bae97e5fa6))
- Replace NOTICE with LICENSE for brand assets, update README ([`aa3b1f2`](https://github.com/TyKolt/kremis/commit/aa3b1f27940e3554bf3109f71790663e3f5ff62f))

## [0.3.0] - 2026-02-14

### Features

- Add Dockerfile for containerized deployment ([`c961dc7`](https://github.com/TyKolt/kremis/commit/c961dc71d1565363ae66f2148ca6fa5dbf0de0cf))
- Add kremis-mcp — MCP server bridge for AI assistants (beta) ([`161003a`](https://github.com/TyKolt/kremis/commit/161003ab7e58a6846d732faa85c450209fa97726))

### Documentation

- Add Docker usage section to README ([`17870aa`](https://github.com/TyKolt/kremis/commit/17870aa96a8c2156dc1caedc789077f86f78c36f))
- Add MCP server section to API.md and CLI.md ([`b56a002`](https://github.com/TyKolt/kremis/commit/b56a002a2df3080bd0375bc138ef57bedd5639ff))
- Add MCP Server to API.md table of contents ([`50542a4`](https://github.com/TyKolt/kremis/commit/50542a4e2760ca81291c8f9ebaecc31c99c499fa))

### Miscellaneous

- Bump version to 0.2.1 ([`44986d4`](https://github.com/TyKolt/kremis/commit/44986d495ede58edb59b80e8ffa5f186e6b660e1))
- Bump version to 0.3.0 ([`3d05679`](https://github.com/TyKolt/kremis/commit/3d05679b36c67e10e179663f3ffc67ba405c50cb))
- Add social/, video/, nul to .gitignore ([`e0d7f04`](https://github.com/TyKolt/kremis/commit/e0d7f0421a2a2d78ecd4d2b6702aeb0a6681b3a0))

## [0.2.0] - 2026-02-11

### Features

- Kremis v0.1.0 - deterministic graph cognitive substrate ([`9f20443`](https://github.com/TyKolt/kremis/commit/9f20443ec7a43987356bde8fca0307a1ea095df9))
- Persist signal attributes and values as node properties ([`f1c51bf`](https://github.com/TyKolt/kremis/commit/f1c51bf28ce2e62be92019f9dc545d998855e376))

### Bug Fixes

- Preserve node properties across export/import and expose via API/CLI ([`8d52eb3`](https://github.com/TyKolt/kremis/commit/8d52eb33c0692192b5c0352df0d7a7c675f6afba))
- Add CLI related query and prevent dangling edges in RedbGraph ([`bb143a0`](https://github.com/TyKolt/kremis/commit/bb143a05a6b00f458e9bfe239a5c00b36804307a))
- Align docs with code, remove dead code, harden rate limiter ([`bc09c60`](https://github.com/TyKolt/kremis/commit/bc09c60a9f3d46ed997de6fc509eb37364b11507))
- Add checks:write permission to audit job in release workflow ([`f375afc`](https://github.com/TyKolt/kremis/commit/f375afc22a7ea4335386c1d10fe295efc6d38dfe))

### Refactoring

- Unify GraphStore trait to eliminate Graph/RedbGraph duplication ([`5504c9a`](https://github.com/TyKolt/kremis/commit/5504c9aaafc191dc23ec077b6f0573ee5888510e))
- Remove related_subgraph duplicate of traverse ([`f7e9be5`](https://github.com/TyKolt/kremis/commit/f7e9be5dd100f016b3e8ef650ccb2c5d9dca1a72))

### Documentation

- Fix _archive reference and update dates ([`330f1e9`](https://github.com/TyKolt/kremis/commit/330f1e9d30eb165f08bb10cafc2178353b04d450))
- Fix incorrect example outputs in API.md ([`3667e12`](https://github.com/TyKolt/kremis/commit/3667e12956177c3b0dc450044d5fa8631d35c1ad))
- Add AI acknowledgment to README, fix docs accuracy ([`426c1a8`](https://github.com/TyKolt/kremis/commit/426c1a8a9dc3c1a679d1e3586a946ac7ba510199))
- Update project documentation. ([`57b12ff`](https://github.com/TyKolt/kremis/commit/57b12ffae5a0b5d8578522404c4eab1624081a2c))
- Clarify Facet trait as extension point ([`34deb9a`](https://github.com/TyKolt/kremis/commit/34deb9a31ea2d3dc046359b34091d0199c08f8e8))
- Clarify stages are informational metrics only ([`3de7e48`](https://github.com/TyKolt/kremis/commit/3de7e4830f86cf7566e0825687d5e5ba7f169c13))
- Simplify AI acknowledgment ([`69f8640`](https://github.com/TyKolt/kremis/commit/69f86408c9885f0b9791de7dabe4bc9dac3b02a2))
- Clarify import command requires file backend ([`424f5f8`](https://github.com/TyKolt/kremis/commit/424f5f8eb839df37e87bebc6dea804b16258b9ab))
- Fix Rust version badge, document properties query ([`b5fc0a5`](https://github.com/TyKolt/kremis/commit/b5fc0a581032d55a0c2e4707c1f5f5120e0e99af))
- Add contributing section to README ([`5d24bc5`](https://github.com/TyKolt/kremis/commit/5d24bc5c910ca6202e06ba5c0c03a99eab201557))
- Restructure README, add architecture doc ([`34e9085`](https://github.com/TyKolt/kremis/commit/34e90851f123b11dc38f91ba5f9d1c69fac3d1c9))

### Dependencies

- Bump bytes 1.11.0 -> 1.11.1 (security fix) ([`69dd68c`](https://github.com/TyKolt/kremis/commit/69dd68cc3aa7c5b1d118b28432c9357673248fda))
- Update dependencies ([`b1dc01f`](https://github.com/TyKolt/kremis/commit/b1dc01f6e5297a2ae8f6d9ea522806218c30dada))

### Miscellaneous

- Remove unused kremis.toml and docs.rs link ([`505b77b`](https://github.com/TyKolt/kremis/commit/505b77b15a0c0c9283c13de07a71c9bc370d1679))
- Hide _archive from repository ([`ee9c22d`](https://github.com/TyKolt/kremis/commit/ee9c22d06736deccf812f2114247cd216966c1e2))
- Hide dev-docs from repository ([`8689fe4`](https://github.com/TyKolt/kremis/commit/8689fe4471da33e9fd769d09cb71e6a2306d20f5))
- Remove unused LRU cache module ([`c37c9c9`](https://github.com/TyKolt/kremis/commit/c37c9c977dc6db30f4230836eaf00a489cdd6251))
- Bump version to 0.2.0, upgrade to edition 2024, update deps ([`2c11661`](https://github.com/TyKolt/kremis/commit/2c116613f42af7c75bf1befd5650a9e83cca24a9))
- Centralize clippy lints in workspace config ([`b670bdd`](https://github.com/TyKolt/kremis/commit/b670bdd957e6c09c180313fb64f0f57e7a2b7888))

---
*Generated by [git-cliff](https://git-cliff.org)*

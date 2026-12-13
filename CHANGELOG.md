# Changelog

Each release lists the project commits included since the previous release.

## 0.1.1-beta11

- docs(android): explain private network and emulator connections (`919d96e`)
- feat(android): show connection details and configure attended sharing (`c1369ae`)
- chore(repo): keep workspace tooling and planning notes local (`a713612`)
- fix(viewer): accept pasted host and port in connection forms (`6f75442`)

## 0.1.1-beta10

- docs(wiki): share the full publishing checklist with contributors (`4a3ee95`)
- ci(wiki): sync the full guide set on pushes and release events (`b69ec60`)
- feat(wiki): render all 17 guides from versioned sources and release assets (`1d52270`)

## 0.1.1-beta9

- fix(android): include the sensor stream dependency on mobile (`78ec2ab`)

## 0.1.1-beta8

- docs: describe hardware readings, workspace controls and setup bundles (`83ca514`)
- ci(release): ship and audit the package builder on desktop platforms (`5c94564`)
- feat(packaging): build branded ZIP and tar bundles for local review (`2ffe372`)
- fix(viewer): separate two-finger taps from scrolling per session (`2695ac2`)
- feat(viewer): expose window, scale and quality actions in quick search (`6d74dfa`)
- feat(viewer): detach terminal and file panes into native windows (`f9614aa`)
- feat(editor): align inserted and deleted lines in upload review (`0ed0e3f`)
- fix(viewer): keep waiting for wake when input is released (`673a482`)
- feat(viewer): show health across linked systems and modern sensors (`d04133f`)

## 0.1.1-beta7

- fix(installer): keep the DeskBolt icon when the setup theme loads (`9a7e9c1`)

## 0.1.1-beta6

- docs(windows): explain portable hosting and tray controls (`474331d`)
- feat(host): open a Windows dashboard and minimize to the notification area (`ab222fa`)
- feat(packaging): install desktop and mobile launcher icons (`f79870c`)
- feat(desktop): embed icons in windows executables, setup and application windows (`b380dc5`)
- feat(icons): render native application icons from the DeskBolt artwork (`95756b7`)
- fix(viewer): keep sign-in controls visible in compact session windows (`4d5c688`)
- fix(host): allow interactive sign-in after the transport handshake (`49a6b4b`)

## 0.1.1-beta5

- docs: explain signed Android upgrades and desktop bundle checks (`58535f3`)
- fix(android): release held keys when leaving remote control (`6546293`)
- feat(packaging): bundle verified desktop releases with reviewed settings (`8bab13f`)
- feat(viewer): show chassis sensor readings in hardware health (`10da498`)
- feat(viewer): dock live file browsers and open shell sessions (`967276c`)
- fix(ci): verify the Android signer and increment APK version codes (`104cf54`)

## 0.1.1-beta4

- fix(android): keep the address book usable on portrait screens (`707b123`)
- fix(android): render the viewer on the activity EGL surface (`910fdc9`)

## 0.1.1-beta3

- docs(viewer): explain workspace, wake, editing and mobile controls (`285d3ed`)
- feat(packaging): bundle a logo and reviewed host settings for manual installation (`c2fb873`)
- fix(viewer): keep file sign-in and mobile session dialogs reachable (`732f166`)
- feat(android): add trackpad gestures and floating session keys (`9215a65`)
- feat(viewer): detach desktop tabs into independent windows (`cb85afe`)
- feat(viewer): dock a terminal, live log or second desktop beside a session (`ce343f3`)
- fix(viewer): use a unique identifier for the action palette (`6956a0b`)
- fix(viewer): simplify hardware fingerprint validation (`f8fe21a`)
- feat(viewer): find saved connections and actions with Ctrl+K (`4b51062`)
- feat(editor): review remote text changes before saving (`dae42a0`)
- feat(viewer): read hardware health over pinned Redfish TLS (`6f239ce`)
- fix(android): respect mobile graphics limits on viewer startup (`2855f5b`)
- fix(ci): only package tags published from the current branch head (`46b3f7a`)
- test(viewer): verify wake defaults when upgrading old address books (`a62eaee`)
- feat(viewer): wake saved desktops before a direct connection (`c718927`)
- fix(android): bundle the native runtime required by the host (`973bbf7`)

## 0.1.1-beta2

- fix(ci): release desktop packages without Android signing secrets (`625cd4b`)
- docs(admin): explain Fleet Wall and command-line checks (`6d1e0d1`)
- feat(cli): support named host sign-in with a one-time code (`50aeec4`)
- feat(cli): mirror changed files to a pinned file-only session (`f5ceee2`)
- feat(cli): evaluate saved playbook results and export reports (`388d5e7`)
- feat(cli): verify signed host manifests and package contents (`d75ac2d`)
- feat(viewer): add a folder Fleet Wall with live session previews (`d6b9171`)
- feat(sysadmin): expose native hardware and utilization summaries (`d4c4281`)
- feat(cli): read pinned address book entries for JSON snapshots (`1d359c5`)
- feat(viewer): reuse authenticated SSH tabs for saved bastion routes (`17099b0`)
- docs(network): explain private routes and local browser sharing (`5b332a6`)
- feat(support): allow direct attended invitations on one interface (`02490a9`)
- feat(relay): prefer peer QUIC and retain pinned TLS fallback (`a66852a`)
- feat(viewer): share an authenticated display in a local browser (`157c956`)
- feat(viewer): route saved connections through active jump sessions (`e403ff9`)
- fix(proto): enable native variant types in standalone Windows tests (`12806a3`)
- feat(support): pair a foreground host with a pinned viewer via relay (`c99cc9b`)
- feat(discovery): list opt-in LAN hosts in Quick Connect (`72b7b91`)
- feat(transport): carry framed channels over separate QUIC streams (`5e7125c`)
- feat(viewer): reconnect after an acknowledged host restart (`2b29fd0`)
- feat(crypto): bind encrypted vault values to their context (`1e2b941`)
- feat(auth): enforce named account channel and file permissions (`127eb48`)
- feat(relay): authenticate bounded TCP pairings and UDP address probes (`ec72250`)
- feat(audit): rotate structured host event logs (`859a003`)
- docs(readme): explain recording, replay and session collaboration (`8a48a85`)
- fix(recording): preserve audio across stream restarts (`7aba9aa`)
- feat(session): share optional named operator cursors (`b8e3b26`)
- feat(comms): draw temporary marks on the host desktop (`b963996`)
- feat(recording): export recordings as MP4 and WebM (`b74e170`)
- feat(recording): capture and replay indexed local sessions (`a84cc8d`)
- feat(session): show viewers and approve exclusive control handoff (`fdd12c8`)
- docs(readme): explain monitor workspaces and host privacy controls (`27a5b97`)
- fix(workspace): preserve pointer routing and refresh dropped displays (`3a5e783`)
- feat(display): discover and capture headless desktop outputs (`6fe94e1`)
- fix(display): keep native mode selection warning-free (`6d90374`)
- feat(privacy): add host-approved curtain and local input controls (`887bce7`)
- feat(display): match viewer size with temporary host display modes (`55babee`)
- feat(viewer): stitch remote displays and open native monitor windows (`8017e98`)
- docs(readme): describe adaptive video and the quality HUD (`bc24441`)
- feat(video): negotiate Android hardware codecs through the NDK (`ca89b5f`)
- feat(video): route Linux motion frames through native GPU codecs (`4f6e7c1`)
- feat(video): use native H.264 and HEVC sessions on macOS (`bb36fa6`)
- feat(video): use optional Windows hardware video transforms (`1c5ffe4`)
- feat(protocol): negotiate video codecs and preserve software fallback (`41758f6`)
- feat(viewer): show live connection quality on the canvas (`05b8893`)
- feat(video): adapt motion quality to frame and latency feedback (`2a0177a`)
- fix(packaging): declare audio prerequisites in the Arch recipe (`108fb94`)
- feat(audio): forward host desktop playback to the viewer (`56f1122`)
- docs(audio): explain host audio permissions and viewer controls (`13fa298`)
- build(audio): provision static codec builds across platforms (`bc51a1e`)
- feat(voice): encode voice with static Opus and echo control (`111aea7`)
- test(transfer): handle keepalives during manifest pagination [skip ci] (`9f9bc71`)
- fix(sync): keep compare results tied to selected exclusions [skip ci] (`7675786`)
- docs(files): explain transfer resume and folder exclusions (`5af2971`)
- feat(transfer): resume verified upload and download checkpoints (`39875b5`)
- feat(sync): page directory manifests with configurable exclusions (`ca52697`)
- feat(transfer): compress eligible chunks on both endpoints (`1e84d8b`)
- fix(comms): deliver each host popup through one route [skip ci] (`c01e770`)
- fix(host): resolve Linux and macOS release lint findings [skip ci] (`eec583a`)
- docs(readme): explain desktop and Android host setup [skip ci] (`3b98fe5`)
- feat(host): integrate native Linux and macOS controls (`b562e6f`)
- feat(host): support per-user desktop host settings (`78bce2f`)
- feat(android): add interactive host gesture and clipboard controls (`8c052b7`)
- fix(ci): install the macOS assembler before verification (`3107760`)
- ci(release): gate publishing on desktop checks and APK signing (`bd18a82`)
- build(appimage): rasterize the DeskBolt icon in Rust (`366392b`)
- docs(readme): link to the public wiki [skip ci] (`0b193b0`)
- ci(wiki): sync public docs from the release and commit history (`48995d8`)

## 0.1.1-beta1

- feat(cursor): capture native Linux and macOS pointer shapes (`9732da4`)
- fix(files): locate native drops within the remote canvas (`eebbebd`)
- fix(cursor): preserve monochrome pointer inversion (`b6118d4`)
- fix(clipboard): decode PNG channels in fixed pixel groups (`477ef48`)
- docs(session): explain cursor, clipboard, and canvas controls (`489e008`)
- feat(cursor): stream Windows cursor deltas and render an overlay (`c6abb65`)
- feat(input): type clipboard text through remote key events (`9fb5383`)
- feat(files): upload files dropped on the remote canvas (`a73ce60`)
- fix(protocol): keep partial frames across session events (`5bca937`)
- feat(clipboard): sync native formats with configurable limits (`0dacd11`)
- feat(proto): frame and encode rich clipboard formats (`50552d5`)

## 0.1.0-beta1

- docs(readme): simplify platform setup and source builds (`9a8d7c5`)
- feat(release): record project commits in the changelog (`95c0ca6`)
- fix(ci): stage and checksum all release packages (`88520a1`)
- fix(android): configure Gradle dependency repositories (`fda00ac`)
- fix(android): restore warning-free JNI and native builds (`7a025ba`)
- fix(ci): pass the Android API level to Cargo NDK (`296ebf4`)
- fix(cli): keep host usage and desktop logs user-facing (`4814a1c`)
- fix(host): simplify the platform prompt policy check (`2f8024b`)
- feat(mcp): exercise DeskBolt channels with loopback checks (`e10c40a`)
- ci(release): verify all features and package default builds (`1977233`)
- test(release): audit desktop binaries and CLI output (`31c8a3a`)
- chore(tooling): register workspace protocol test tools (`0157468`)
- fix(ci): fix Linux dev headers and replace failing Android setup action (`87d7b3e`)
- docs(readme): update Linux build prerequisites with XCB, DRM, GBM, and fontconfig (`14b8e28`)
- fix(macos): import tracing info macro in macOS platform module (`17f545f`)
- fix(ci): fix deb/rpm pre-release versions and cargo install flags in workflow (`9905faa`)
- build(android): add gradle.properties enabling AndroidX for AGP 8.7 (`de17b62`)
- fix(scripts): add scripts directory to sys.path for unittest module invocation (`34a62de`)
- fix(ci): trigger release workflow on master and active branch (`01770dc`)
- chore(git): add conventional commit message template (`9c3e5c3`)
- docs(readme): add vector app icon, platform guides, wire protocol, and design docs (`b160dfa`)
- ci(release): add commit-driven version bumper and multi-platform release workflow (`94a6727`)
- build(packaging): add Windows NSIS installer, Linux packages, and Android build project (`994a92e`)
- feat(viewer): add desktop manager, SQLite phonebook, OOB control, and admin UI (`63ed897`)
- feat(server): add cross-platform host, Session-0 agent, policy ACLs, and admin handlers (`60ff465`)
- feat(proto): add TLS framing, Argon2id auth, codecs, and shared voice engine (`837aeef`)
- chore(repo): initialize workspace manifest, license, and gitignore rules (`ff6eae2`)

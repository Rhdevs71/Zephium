# Download-manager fixture

Lab/QA only. It mirrors the shape of IDM Integration Module and Mister
Download Manager: `downloads` + `nativeMessaging` + `contextMenus`, handing
the URL to a desktop companion and cancelling the browser download only
after the companion accepts.

Native host name: `app.basunanda.download-manager-fixture`. Register a host
manifest for it the way Chrome expects on Windows (registry default value
under `HKCU\Software\Google\Chrome\NativeMessagingHosts\<name>` pointing at
a manifest whose `allowed_origins` names this extension's ID), with a host
program that answers one length-prefixed JSON frame such as
`{"accepted": true}`.

Installed unpacked, this fixture must be **refused** native access:
external hosts require an authenticated store package whose reviewed
permissions declared `nativeMessaging`. The popup then shows the refusal.
Acceptance is qualified with a store-signed package (IDM/MDM themselves),
not with this folder.

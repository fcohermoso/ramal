# Privacy

[Español](#privacidad)

Ramal does not collect usage data and has no telemetry. It has no server of its own and no accounts.

## What Ramal does on the network by itself

**The copy from GitHub** (the `setup.exe`) looks for a newer version of Ramal: once, a few seconds after it opens, and when you choose "Check for Updates".

- It reads two files of the [latest release on GitHub](https://github.com/fcohermoso/ramal/releases/latest): `latest.json`, which says what the latest version is, and its signature, `latest.json.sig`.
- If you choose "Install and Restart", it also downloads the installer of that version from the same release. It never does it by itself.
- GitHub sees your IP address, as with any page you visit, and the header `User-Agent: Ramal/<version>`, with the version you have. Ramal sends no identifier, nothing about your system, and nothing about your repositories.
- What GitHub does with that is in the [GitHub Privacy Statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).
- To turn it off, untick "Check for updates when Ramal starts" in Preferences. Then Ramal only looks when you choose "Check for Updates".

**The copy from the Microsoft Store** does not connect to anything by itself. The Store updates it.

## Everything else

- git makes the rest of the connections (fetch, pull, push, clone…), to the remotes that you configure and with your credentials.
- The links you click open in your browser.
- Your preferences and the state of your repositories stay on your computer.

Questions: [open an issue](https://github.com/fcohermoso/ramal/issues).

---

# Privacidad

Ramal no recoge datos de uso ni tiene telemetría. No tiene servidor propio ni cuentas.

## Lo que Ramal hace en red por su cuenta

**La copia de GitHub** (el `setup.exe`) busca si hay una versión más nueva de Ramal: una vez, unos segundos después de abrirse, y cuando eliges "Buscar actualizaciones".

- Lee dos ficheros de la [última release en GitHub](https://github.com/fcohermoso/ramal/releases/latest): `latest.json`, que dice cuál es la última versión, y su firma, `latest.json.sig`.
- Si eliges "Instalar y reiniciar", baja también el instalador de esa versión, de la misma release. Nunca lo hace por su cuenta.
- GitHub ve tu dirección IP, como con cualquier página que visitas, y la cabecera `User-Agent: Ramal/<versión>`, con la versión que tienes. Ramal no envía ningún identificador, ni nada sobre tu sistema o tus repositorios.
- Lo que GitHub hace con eso está en la [declaración de privacidad de GitHub](https://docs.github.com/es/site-policy/privacy-policies/github-general-privacy-statement).
- Para que no lo haga, desmarca "Buscar actualizaciones al arrancar" en Preferencias. Así Ramal solo busca cuando eliges "Buscar actualizaciones".

**La copia de Microsoft Store** no se conecta a nada por su cuenta. La actualiza la Store.

## Todo lo demás

- El resto de las conexiones (fetch, pull, push, clone…) las hace git, a los remotos que tú configuras y con tus credenciales.
- Los enlaces en los que haces clic se abren en tu navegador.
- Tus preferencias y el estado de tus repositorios se quedan en tu equipo.

Preguntas: [abre una issue](https://github.com/fcohermoso/ramal/issues).

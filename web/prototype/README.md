# prototype

The real app, with made-up sample data instead of a server. It is for trying out the screens, and is on GitHub Pages: <https://diogobettencourt.github.io/Mimir/>.

Anyone with the address can open it. It has no accounts and no database, and never talks to the [API](../../api/README.md). What someone changes stays in their own browser, also the pictures that they add to a story.

## What is in it

- Three sample Wars with a campaign each: one with a few games, stories and kill teams, a long one for the replay, and one whose campaign the sample player can join.
- A bar that is not a part of the app. It switches between three sample players and being signed out, shows the app as on a phone or a computer, and starts over.

These do not work, because they need the server: invite codes, signing in with Discord, which leads straight to the sample player, and the list of changes of a campaign. The stand-in does not check the rules as the server does.

| File | Job |
| --- | --- |
| `standin.js` | Answers the requests to the API, with the sample data in it, and adds the bar |
| `first-page.js`, `first-planet.webp` | The first page of the sample player, which shows [before the app has loaded](../README.md#the-first-page). `pictures.mjs` in `web/browser-test/` makes them |
| `prototype.css` | The look of the bar |
| `view.html` | Shows the app in a frame with the size of a phone or a computer |
| `build.sh` | Builds the app for the folder that it is in, and adds these files |

When the API changes, change `standin.js` too. **Only add made-up data**, never names, stories or results of real players. A new version of the file starts over in every browser.

## Build

[Build `map3d`](../../map3d/README.md#build) and [`galaxy`](../../galaxy/README.md#build) first. Then, with the folder of the website:

```sh
web/prototype/build.sh /mimir
```

The result goes to `web/prototype/dist/`. To test it, run `npm run prototype` in `web/browser-test/`, as for [the app itself](../README.md#test). It opens a page of every kind from its own address, on a phone and a wide screen.

## Put it online

The [Prototype workflow](../../.github/workflows/prototype.yml) does this for each change on the main branch, except for changes to the server or to documents only. It can also be started by hand on the Actions page.

Once, before the first time: under Settings, Pages, choose "GitHub Actions" as the source. To take it offline, choose "Unpublish site" there and disable the workflow.

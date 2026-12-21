---
title: Private transaction details
---

Synchronizing gives ZKool the amounts of your shielded transactions, but not
their details: the **memo**, the **recipient** and the **fee**. These are
fetched afterwards, one transaction at a time.

By default, ZKool asks your server for each transaction by its id. The server
cannot read the memo or a shielded recipient, but it can tell which
transactions are yours, and that they belong to the same wallet.

With **Private transaction details**, ZKool looks them up without revealing
which transactions it wants. This works on Mainnet only.

## Turn it on

Open the Settings page and choose a mode under *Private transaction details*.

![Private transaction details =450x](./images/45.private_details.png)

| Mode | Private lookup possible | Private lookup not possible |
| --- | --- | --- |
| **Off** (default) | Asks your server by id | Asks your server by id |
| **When possible** | Looked up privately | Asks your server by id |
| **Always** | Looked up privately | Left without details until you decide |

Choose *When possible* to get all your details with fewer public requests.
Choose *Always* if ZKool must not reveal a shielded transaction without asking
you first.

::: important
The setting applies from now on. Your server has already seen the transactions
whose details were fetched before you turned it on.
:::

## What can be looked up privately

Private lookups cover the **Ironwood** pool: payments you receive in Ironwood,
and payments you make from your shielded funds to an Ironwood address.

These are not possible privately:

- Payments received in Sapling or Orchard, and payments that leave change
  there.
- Payments to a Sapling or transparent address.
- Payments you made that were synchronized while the setting was Off, or by a
  version older than 6.41.

::: warning
Transactions that involve your own transparent addresses are always requested
by id, even with *Always*. Your server knows about them already, because
ZKool has to [ask for your transparent addresses](./tor.md#transparent-data).
:::

## When details are missing

The account page shows a warning when some transactions have no details. Tap it
to see why.

![Transactions without details =450x](./images/46.missing_details.png)

| Reason | What happens next |
| --- | --- |
| *not fetched yet* | They are fetched after the next synchronization. |
| *only available with a public request* | Nothing, until you fetch them publicly. |
| Anything else, such as *the private details server is busy* | The last attempt failed. ZKool tries again after the next synchronization. |

A private lookup that fails is never replaced by a public request. With *When
possible*, you may still see *only available with a public request*: ZKool waits
for you when the private answer does not account for the whole amount of a
payment.

The warning can also appear when the setting is Off, if your server could not
provide the details.

### Fetch them publicly

You can ask your server for the missing details:

- **Fetch all publicly**, in the warning of the account page, fetches them for
  every transaction the warning counts.
- **Fetch publicly**, on the page of a transaction, fetches them for that one
  only.

![Fetch publicly =450x](./images/47.fetch_publicly.png)

ZKool names the server and what it will learn, and asks you to confirm. Your
setting does not change. The buttons are hidden while ZKool is offline.

## How it works

ZKool uses *Private Information Retrieval* (PIR). It sends an encrypted query
to a second server, the **private details server**. That server computes the
answer over its whole database without being able to tell which record was
asked for. ZKool decrypts the answer, then reads the memo and the recipient
with your keys.

The private details server still sees your IP address, when you connect and how
many lookups you make. The lookups use the transport selected in the Settings
page, so you can hide your IP address with [TOR or a proxy](./tor.md).

A lookup uses more data than a public request: about 250 kB for each Ironwood
output of a transaction.

### The server

The *Private details server* field appears when the setting is on. Leave it
empty to use the default server, `https://wallet-pir.valargroup.dev`, which is
run by a third party. To use another one, enter its address. It must start with
`https://`.

### With Nym

The setting is greyed out when you connect through Nym. The details are then
requested from your server by id, through the mixnet. This hides your IP
address, but your server can still see which transactions are requested.

## GraphQL

The `setPrivateDetails` mutation changes the setting (`OFF`, `WHEN_POSSIBLE` or
`ALWAYS`). The `missingDetails` field of a transaction gives the reason its
details are missing, and the `fetchDetailsPublicly` mutation requests them from
your server.

---
title: Ledger
---

ZKool works with the **official** Zcash app by Ledger. It supports the
transparent and the Orchard / Ironwood pools, and follows the regular
derivation of the seed phrase.

## Zondax Accounts

ZKool no longer supports the **Zcash Shielded** app by Zondax: it signs
v4 transactions, which the network no longer accepts.

Accounts made with the Zondax app become view-only accounts when ZKool
starts. They keep their history and balance, but they cannot spend.

To spend from them, restore the seed phrase of the Zondax app in a new
account:

1. create a new account, turn on "Restore Account?",
1. enter the seed phrase,
1. switch on "Advanced Options" and turn on the **"Zondax Ledger Seed (Sapling)"**
   switch,
1. enter the account index and the birth height, then save.

The switch only shows when the key is a seed phrase.
The restored account has the transparent and Sapling pools of the Zondax app,
and it is a regular account: the keys are in ZKool, not on a device.

## Requirements

ZKool is compatible with the Ledger NanoS+, NanoX, Stax, Flex and later.
It is _not_ compatible with the Ledger NanoS.

Install the Zcash app using Ledger Live.

::: important
The Ledger apps can be finnicky. They sometimes stop responding to commands from the
host app without notice. I have the best experience when **I connect the
device, unlock it and launch the Zcash app before starting ZKool**.
:::

## For Linux Users

If you have permission errors:

From the [Ledger website](https://support.ledger.com/article/115005165269-zd)

- Open the terminal on your computer.
- Run: `wget -q -O - https://raw.githubusercontent.com/LedgerHQ/udev-rules/master/add_udev_rules.sh | sudo bash`
- Try again to access My Ledger or perform the Genuine check.

## Importing a Ledger account

![Import Ledger Account =450x](./images/32.import.png)

Create a new account as usual, switch on "Advanced Options" and then:

1. enter the account name,
1. **turn on the "H/W Ledger" switch**,
1. enter the account index. 0 for the default account,
1. enter the **birth height**: the block height at which the account was
   created[^1].

Leave the key field blank: the viewing key is imported from the device.
Save the new account.

:::warning
Make sure the Ledger is **connected** and **unlocked**. The Zcash
app MUST be running. Ledger Live or other apps that use the Ledger MUST NOT be running.
:::

> Importing a Ledger account takes around 1 minute. At some point, you will be
> requested to review some addresses/keys on the device and approve.

If the import fails or takes too long, disconnect/reconnect the device and
restart ZKool.

:::tip
When the Ledger performs a task, its UI freezes and the buttons
are unresponsive. If you are waiting and expecting the Ledger
to be working, click on the buttons to check that it is indeed processing.
:::

::: note
A Ledger account always uses an internal address for the change.
:::

If you enter a seed phrase with the "H/W Ledger" switch on, ZKool creates
a regular seed phrase account instead: the official app derives its keys
the same way.

## Scan Transparent Addresses

If you have received funds in this account, be sure to scan for alternative
addresses because the Ledger Live app rotates addresses. ZKool offers
the scan when the account is created.

## Sync

Sync to get the transaction history and balance.

## Receive/Send

To receive funds, you just need the address. You don't need the device itself.

Sending is not different from sending from a regular account.
The device asks you to confirm the transaction.

> *Signing a Ledger transaction may take several minutes.*

## New Diversified Addresses

Pressing the new diversified address button works as for a regular account.

[^1]: an earlier block works too.

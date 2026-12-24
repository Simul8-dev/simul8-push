# Simul8:Push - the APNs and FCM push provider endpoints

The two device-push provider endpoints the platform's push service already
calls, with the providers' response shapes unchanged.

## What it stands in for

- **APNs** - `POST /3/device/{token}` with `apns-topic`, `apns-push-type`, the
  `aps` JSON body, and the `apns-id` response header
- **FCM v1** - `POST /v1/projects/{project}/messages:send` with the
  `{ message: { token, notification, data } }` body

## How an environment adopts it

An environment's `push.providers` row whose `config.host` names the simulator
(APNs), or whose FCM project reaches the simulator, gets the provider's answer
unchanged.

## What it guarantees

A device token the seeded world does not know is refused with the provider's
own error rather than reported as delivered - the simulator never invents a
successful delivery for a device it has no seed for.

## Full documentation

- [Architecture (DDD)](design)
- [Business rules (BRD)](business)
- [Security](security)
- [Overview (repo README)](/docs/reference/push/)

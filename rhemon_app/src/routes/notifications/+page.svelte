<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import SignedInPage from '#lib/features/auth/SignedInPage.svelte';
	import NotificationsView from '#lib/features/notifications/NotificationsView.svelte';
	import { m } from '#lib/paraglide/messages.js';
</script>

<SignedInPage
	title={m.account_notifications()}
	lead={m.notifications_lead()}
	signedOutTitle={m.notifications_signed_out()}
>
	<NotificationsView />
</SignedInPage>

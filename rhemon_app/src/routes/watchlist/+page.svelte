<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import SignedInPage from '#lib/features/auth/SignedInPage.svelte';
	import WatchlistView from '#lib/features/watchlist/WatchlistView.svelte';
	import { m } from '#lib/paraglide/messages.js';
</script>

<SignedInPage
	title={m.account_watchlist()}
	lead={m.watchlist_lead()}
	signedOutTitle={m.watchlist_signed_out()}
>
	<WatchlistView />
</SignedInPage>

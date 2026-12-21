<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import AccountDetails from '#lib/features/console/identities/AccountDetails.svelte';
	import type { PageProps } from './$types';

	let { params }: PageProps = $props();
</script>

{#key params.username}
	<AccountDetails username={params.username} />
{/key}

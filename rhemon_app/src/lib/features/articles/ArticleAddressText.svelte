<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { page } from '$app/state';
	import { resolveArticlePath, type ArticleAddress } from './address.ts';

	interface Props {
		address: ArticleAddress;
	}

	let { address }: Props = $props();

	const path = $derived(new URL(resolveArticlePath(address), page.url.href).pathname);
</script>

<bdi class="address" lang="" translate="no">{path}</bdi>

<style>
	.address {
		font-weight: var(--font-weight-medium);
		overflow-wrap: anywhere;
	}
</style>

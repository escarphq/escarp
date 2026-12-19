<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';

	interface Props {
		username: string;
	}

	let { username }: Props = $props();
</script>

<a href={resolve('/@[username]', { username })}>{username}</a>

<style>
	a {
		color: inherit;
		overflow-wrap: anywhere;
	}

	a:hover {
		color: var(--color-accent);
	}
</style>

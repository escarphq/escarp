<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import RoleEditor from '#lib/features/console/roles/RoleEditor.svelte';
	import type { PageProps } from './$types';

	let { params }: PageProps = $props();
</script>

{#key params.role}
	<RoleEditor roleId={params.role} />
{/key}

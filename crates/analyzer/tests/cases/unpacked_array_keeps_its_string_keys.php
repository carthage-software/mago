<?php

declare(strict_types=1);

function unpacked_mixed_keeps_its_keys(mixed $m): string
{
    /** @mago-expect analysis:invalid-array-element */
    $r = [...$m];

    return isset($r['react']) ? 'react' : 'none';
}

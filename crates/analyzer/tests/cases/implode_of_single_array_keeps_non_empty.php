<?php

declare(strict_types=1);

/** @param non-empty-string $value */
function implode_single_takes_non_empty(string $value): void
{
    echo $value;
}

/** @param non-empty-string $piece */
function implode_single_array(string $piece): void
{
    implode_single_takes_non_empty(implode([$piece]));
    implode_single_takes_non_empty(join([$piece]));
    implode_single_takes_non_empty(implode(',', [$piece]));
}

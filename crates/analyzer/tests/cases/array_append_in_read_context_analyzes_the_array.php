<?php

declare(strict_types=1);

function array_append_in_read_context(): void
{
    // @mago-expect analysis:array-append-in-read-context,undefined-variable
    $array_append_missing[];
}

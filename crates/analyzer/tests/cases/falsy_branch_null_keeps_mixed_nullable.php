<?php

declare(strict_types=1);

function falsy_branch_null(mixed $value): string
{
    if (!$value) {
        $value = null;
    }

    if ($value === null) {
        return 'empty';
    }

    return 'set';
}

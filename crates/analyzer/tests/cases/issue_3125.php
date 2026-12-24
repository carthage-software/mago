<?php

declare(strict_types=1);

function issue_3125(mixed $t): void
{
    if (empty($t)) {
        return;
    }

    // @mago-expect analysis:mixed-array-access
    unset($t['a']);

    if (empty($t)) {
        echo 'emptied';
    }
}

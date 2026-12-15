<?php

declare(strict_types=1);

function catch_sees_throwing_branch(bool $missing): string
{
    $reason = null;

    try {
        if ($missing) {
            $reason = 'missing file';
            throw new RuntimeException();
        }
    } catch (RuntimeException) {
        if ($reason === null) {
            return 'imported';
        }

        return $reason;
    }

    return 'imported';
}

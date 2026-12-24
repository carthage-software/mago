<?php

declare(strict_types=1);

/** @param non-empty-list<string> $candidates */
function break_before_assignment(array $candidates): string
{
    foreach ($candidates as $candidate) {
        if ($candidate === 'x') {
            break;
        }

        $picked = $candidate;
    }

    return $picked;
}

/** @param non-empty-list<string> $candidates */
function break_after_assignment(array $candidates): string
{
    foreach ($candidates as $candidate) {
        $picked = $candidate;
        if ($candidate === 'x') {
            break;
        }
    }

    return $picked;
}

/** @param non-empty-list<string> $candidates */
function break_before_assignment_checked(array $candidates): string
{
    foreach ($candidates as $candidate) {
        if ($candidate === 'x') {
            break;
        }

        $picked = $candidate;
    }

    return $picked ?? '';
}

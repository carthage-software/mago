<?php

declare(strict_types=1);

function branch_assignment_take(int $value): int
{
    return $value;
}

function if_branch_assignment(?ArrayObject $items): int
{
    $count = $items?->count();

    if (null === $count) {
        $count = 0;
    }

    if (null === $items) {
        return branch_assignment_take($count);
    }

    return $count;
}

/**
 * @param list<int> $values
 */
function if_branch_loop_assignment(?ArrayObject $items, array $values, bool $scan): ?int
{
    $count = $items?->count();

    if ($scan) {
        foreach ($values as $value) {
            $count = $value;
        }
    }

    if (null === $items) {
        /** @mago-expect analysis:possibly-null-argument */
        return branch_assignment_take($count);
    }

    return $count;
}

/**
 * @param list<int> $values
 */
function elseif_branch_loop_assignment(?ArrayObject $items, array $values, bool $scan): ?int
{
    $count = $items?->count();

    if (null !== $count) {
        echo $count;
    } elseif ($scan) {
        foreach ($values as $value) {
            $count = $value;
        }
    }

    if (null === $items) {
        /** @mago-expect analysis:possibly-null-argument */
        return branch_assignment_take($count);
    }

    return $count;
}

/**
 * @param list<int> $values
 */
function else_branch_loop_assignment(?ArrayObject $items, array $values, bool $keep): ?int
{
    $count = $items?->count();

    if ($keep) {
        echo 1;
    } else {
        foreach ($values as $value) {
            $count = $value;
        }
    }

    if (null === $items) {
        /** @mago-expect analysis:possibly-null-argument */
        return branch_assignment_take($count);
    }

    return $count;
}

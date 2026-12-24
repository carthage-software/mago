<?php

declare(strict_types=1);

function closure_capturing_by_reference_returns_declared_type(): void
{
    $count = null;
    $getCount = static function () use (&$count): ?int {
        return $count;
    };

    $count = 5;
    $called = $getCount();
    if ($called === 3) {
        echo 'three';
    }
}

/**
 * @param callable(callable(): void): void $run
 */
function closure_capturing_by_reference_settled_later(callable $run): ?string
{
    $result = null;
    $getResult = static function () use (&$result): ?string {
        return $result;
    };

    $run(static function () use (&$result): void {
        $result = 'ok';
    });

    $settled = $getResult();
    if ($settled !== null) {
        return $settled;
    }

    return null;
}

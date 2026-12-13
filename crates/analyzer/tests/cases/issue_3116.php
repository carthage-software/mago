<?php

declare(strict_types=1);

/** @param list<array{amount: numeric-string}> $rows */
function issue_3116_take(array $rows): void
{
}

function issue_3116(int $count): void
{
    $rows = [];

    $fill = static function () use (&$rows, $count): void {
        for ($i = 0; $i < $count; ++$i) {
            $rows[] = ['amount' => '10.00'];
        }

        issue_3116_take($rows);
    };

    $fill();
}

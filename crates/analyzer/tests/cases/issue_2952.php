<?php

declare(strict_types=1);

/**
 * @template T
 */
final class Issue2952Box
{
    /**
     * @param T $value
     */
    public function __construct(
        private readonly mixed $value,
    ) {}

    /**
     * @return T
     */
    public function get(): mixed
    {
        return $this->value;
    }
}

final class Issue2952Product {}

function issue_2952_take(Issue2952Product $_product): void {}

/**
 * @param callable(Issue2952Box<Issue2952Product>): void $listener
 */
function issue_2952_listen(callable $listener): void
{
    $listener(new Issue2952Box(new Issue2952Product()));
}

issue_2952_listen(function ($box): void {
    issue_2952_take($box->get());
});

issue_2952_listen(function (Issue2952Box $box): void {
    issue_2952_take($box->get());
});

issue_2952_listen(function (?Issue2952Box $box): void {
    if (null !== $box) {
        issue_2952_take($box->get());
    }
});

issue_2952_listen(fn (Issue2952Box $box) => issue_2952_take($box->get()));

$values = array_map(fn (int $value): bool => 4 === $value, [1, 2, 3]);

<?php

declare(strict_types=1);

final class Violations implements Countable
{
    /** @var list<string> */
    private array $items = [];

    public function add(string $item): void
    {
        $this->items[] = $item;
    }

    #[Override]
    public function count(): int
    {
        return count($this->items);
    }
}

/**
 * @param list<string> $inputs
 */
function validate(Violations $violations, array $inputs): bool
{
    if (count($violations) > 0) {
        return false;
    }

    foreach ($inputs as $input) {
        if ($input === '') {
            $violations->add('empty input');
        }
    }

    if (count($violations) === 0) {
        return true;
    }

    return false;
}

function added_in_branch(Violations $violations): bool
{
    if (count($violations) > 0) {
        return false;
    }

    if (rand(0, 1) === 1) {
        $violations->add('maybe');
    }

    return count($violations) === 0;
}

function added_in_loop(Violations $violations): bool
{
    if (count($violations) !== 0) {
        return false;
    }

    while (rand(0, 1) === 1) {
        $violations->add('again');
    }

    if (count($violations) === 0) {
        return true;
    }

    return false;
}

function added_elsewhere(Violations $violations): bool
{
    if (count($violations) > 0) {
        return false;
    }

    fill($violations);

    if (count($violations) === 0) {
        return true;
    }

    return false;
}

function fill(Violations $violations): void
{
    $violations->add('filled');
}

/**
 * @param list<string> $items
 */
function counted_list(array $items): string
{
    if (count($items) > 0) {
        return $items[0];
    }

    return '';
}

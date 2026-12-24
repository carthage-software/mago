<?php

declare(strict_types=1);

class CountOfCountableItems implements Countable
{
    public ?string $name = null;

    public function count(): int
    {
        $this->name = 'a';

        return 1;
    }
}

function count_of_countable_runs_its_count_method(CountOfCountableItems $items): void
{
    $items->name = null;
    count($items);

    if ($items->name === null) {
        echo 'still null';
    }
}

/**
 * @param list<int> $values
 */
function count_of_array_has_no_effect(array $values): void
{
    // @mago-expect analysis:unused-statement
    count($values);
}

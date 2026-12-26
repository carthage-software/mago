<?php

/** @param list<int> $values */
function append(array &$values, int $value = 1): int
{
    $values[] = $value;

    return count($values);
}

/** @param list<int> $values */
function append_to(int $value, array &$values): int
{
    $values[] = $value;

    return count($values);
}

function with_optional_reference(int $value, int &$_count = 0): int
{
    return $value;
}

final class Values
{
    /** @var list<int> */
    public array $values = [3, 1];

    /** @param list<int> $values */
    public static function append(array &$values): int
    {
        $values[] = 1;

        return count($values);
    }

    public function sorted(): bool
    {
        return $this->values |> sort(...); // @mago-expect analysis:invalid-pass-by-reference
    }
}

/** @param list<int> $values */
function rejected(array $values): void
{
    $values |> sort(...); // @mago-expect analysis:invalid-pass-by-reference
    $values |> append(...); // @mago-expect analysis:invalid-pass-by-reference
    $values |> append(?, 2); // @mago-expect analysis:invalid-pass-by-reference
    $values |> append_to(values: ?, value: 2); // @mago-expect analysis:invalid-pass-by-reference
    $values |> append_to(2, ...); // @mago-expect analysis:invalid-pass-by-reference
    $values |> Values::append(...); // @mago-expect analysis:invalid-pass-by-reference
    $values |> 'append'; // @mago-expect analysis:invalid-pass-by-reference
    ($values) |> append(...); // @mago-expect analysis:invalid-pass-by-reference
    [1, 2] |> append(...); // @mago-expect analysis:invalid-pass-by-reference
    // @mago-expect analysis:invalid-pass-by-reference
    $values |> (function (array &$values): int {
        $values = [];

        return 1;
    });
}

/** @param list<int> $values */
function accepted(array $values, string $subject): int
{
    1 |> with_optional_reference(...);
    $values |> array_multisort(...);
    $values |> count(...);
    append($values);
    $matches = null;

    return $subject |> preg_match('/a/', ?, $matches);
}

/** @return list{3, 1} */
function pipe_keeps_the_input_type(): array
{
    $values = [3, 1];
    $values |> array_multisort(...);

    return $values;
}

<?php

/**
 * @param list<int> $numbers
 *
 * @return list<int>
 */
function closure_in_pipe_input(array $numbers): array
{
    // @mago-expect analysis:missing-parameter-type,missing-return-type
    return array_map(fn($number) => $number, $numbers) |> array_map(fn($number) => $number, ?);
}

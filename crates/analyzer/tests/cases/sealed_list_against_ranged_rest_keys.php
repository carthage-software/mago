<?php

declare(strict_types=1);

/** @return array{0: int, ...<int<0, 5>, mixed>} */
function one(): array
{
    return [1];
}

/** @return array{0: int, ...<int<0, 5>, mixed>} */
function two(): array
{
    return [1, 2];
}

/** @return array{0: int, ...<int<0, 1>, mixed>} */
function too_many(): array
{
    // @mago-expect analysis:invalid-return-statement
    return [1, 2, 3];
}

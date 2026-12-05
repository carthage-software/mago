<?php

declare(strict_types=1);

define(value: 1, constant_name: 'REORDERED_CONSTANT');
define(constant_name: 'NAMED_CONSTANT', value: 'a');

function read_reordered(): int
{
    return REORDERED_CONSTANT;
}

function read_named(): string
{
    return NAMED_CONSTANT;
}

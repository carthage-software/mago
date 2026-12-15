<?php

declare(strict_types=1);

class LooseStringableObject
{
    public function __toString(): string
    {
        return 'bar';
    }
}

class LooseOpenObject {}

final class LooseFinalObject {}

function loose_takes_string(string $s): void
{
    echo $s;
}

function loose_object_on_the_left(string $s, LooseStringableObject $a): void
{
    if ($a == $s) {
        loose_takes_string($s);
    }
}

function loose_object_on_the_right(string $s, LooseStringableObject $a): void
{
    if ($s == $a) {
        loose_takes_string($s);
    }
}

function loose_general_object(string $s, object $o): void
{
    if ($o == $s) {
        loose_takes_string($s);
    }
}

function loose_open_class(string $s, LooseOpenObject $o): void
{
    if ($o == $s) {
        loose_takes_string($s);
    }
}

function loose_stringable_interface(string $s, Stringable $o): void
{
    if ($o == $s) {
        loose_takes_string($s);
    }
}

function loose_final_class_without_to_string(string $s, LooseFinalObject $o): void
{
    if ($o == $s) {
        // @mago-expect analysis:no-value
        loose_takes_string($s);
    }
}

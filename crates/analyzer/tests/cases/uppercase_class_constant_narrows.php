<?php

final class A
{
    public function only_a(): void
    {
    }
}

function upper(object $o): void
{
    if ($o::CLASS === A::CLASS) {
        $o->only_a();
    }
}

function swapped(object $o): void
{
    if (A::Class === $o::Class) {
        $o->only_a();
    }
}

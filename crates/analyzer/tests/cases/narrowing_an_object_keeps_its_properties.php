<?php

declare(strict_types=1);

class NarrowKeepsParent
{
    public ?NarrowKeepsValue $value = null;
}

final class NarrowKeepsChild extends NarrowKeepsParent {}

final class NarrowKeepsRedeclared extends NarrowKeepsParent
{
    public ?NarrowKeepsValue $value = null;
}

final class NarrowKeepsValue
{
    public function yay(): string
    {
        return 'yay';
    }
}

function narrow_keeps_instanceof(NarrowKeepsParent $v): string
{
    if ($v->value !== null) {
        if ($v instanceof NarrowKeepsChild) {
            return $v->value->yay();
        }
    }

    return '';
}

function narrow_keeps_elseif(NarrowKeepsParent $v): string
{
    if ($v->value === null) {
        return '';
    }

    if ($v instanceof NarrowKeepsRedeclared) {
        return 'other';
    } elseif ($v instanceof NarrowKeepsChild) {
        return $v->value->yay();
    } else {
        return $v->value->yay();
    }
}

function narrow_keeps_is_a(NarrowKeepsParent $v): string
{
    if ($v->value !== null && is_a($v, NarrowKeepsChild::class)) {
        return $v->value->yay();
    }

    return '';
}

function narrow_drops_redeclared(NarrowKeepsParent $v): string
{
    if ($v->value !== null) {
        if ($v instanceof NarrowKeepsRedeclared) {
            return $v->value->yay();
        }
    }

    return '';
}

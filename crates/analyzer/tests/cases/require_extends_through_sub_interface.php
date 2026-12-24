<?php

declare(strict_types=1);

class RequiredModel
{
    public int $id = 0;

    public function save(): bool
    {
        return true;
    }
}

/**
 * @require-extends RequiredModel
 */
interface RequiresModel
{
}

interface StillRequiresModel extends RequiresModel
{
}

function save_through_sub_interface(StillRequiresModel $model): int
{
    $model->save();

    return $model->id;
}

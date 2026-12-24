<?php

declare(strict_types=1);

class TemplatedRecordModel
{
}

final class TemplatedRecordProduct extends TemplatedRecordModel
{
    public string $sku = 'x';
}

final class TemplatedRecordCategory extends TemplatedRecordModel
{
}

/**
 * @template TModel of TemplatedRecordModel
 */
abstract class TemplatedRecordPage
{
    /**
     * @var null|TModel
     */
    public null|TemplatedRecordModel $record = null;
}

/**
 * @extends TemplatedRecordPage<TemplatedRecordModel>
 *
 * @property TemplatedRecordProduct $record
 */
final class TemplatedRecordProductPage extends TemplatedRecordPage
{
    public function sku(): string
    {
        return $this->record->sku;
    }
}

/**
 * @extends TemplatedRecordPage<TemplatedRecordCategory>
 *
 * @property TemplatedRecordProduct $record
 */
final class TemplatedRecordCategoryPage extends TemplatedRecordPage
{
    public function record(): null|TemplatedRecordModel
    {
        return $this->record;
    }
}

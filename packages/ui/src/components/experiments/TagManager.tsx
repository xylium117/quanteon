import React, { forwardRef, useState, useCallback, useMemo, type ReactNode, type ChangeEvent, type KeyboardEvent, type FocusEvent } from 'react';
import { cn } from '@/utils/cn';
import {
  Tag,
  X,
  Plus,
  Search,
  Filter,
  ChevronDown,
  ChevronUp,
  Check,
  Edit2,
  Trash2,
  MoreHorizontal,
  Copy,
  Download,
  Upload,
} from 'lucide-react';
import type { StoredExperiment } from '@quanteon/core';
import {
  Button,
  Input,
  Select,
  Badge,
  Dropdown,
  type DropdownItem,
  Tooltip,
  Card,
  CardHeader,
  CardContent,
  Tabs,
  TabsTrigger,
  TabsContent,
  Toggle,
} from '@/components/ui';

export interface TagManagerProps {
  experiments: StoredExperiment[];
  selectedTags?: string[];
  onTagsChange?: (tags: string[]) => void;
  onTagClick?: (tag: string) => void;
  onTagCreate?: (tag: string) => void;
  onTagRename?: (oldTag: string, newTag: string) => void;
  onTagDelete?: (tag: string) => void;
  onFilterChange?: (tags: string[]) => void;
  mode?: 'manage' | 'filter' | 'select';
  showCounts?: boolean;
  showSearch?: boolean;
  showActions?: boolean;
  maxTags?: number;
  placeholder?: string;
  className?: string;
}

const DEFAULT_TAG_COLORS = [
  'bg-quanteon-primary/20 text-quanteon-primary border-quanteon-primary/30',
  'bg-quanteon-success/20 text-quanteon-success border-quanteon-success/30',
  'bg-quanteon-warning/20 text-quanteon-warning border-quanteon-warning/30',
  'bg-quanteon-error/20 text-quanteon-error border-quanteon-error/30',
  'bg-purple-500/20 text-purple-400 border-purple-500/30',
  'bg-pink-500/20 text-pink-400 border-pink-500/30',
  'bg-cyan-500/20 text-cyan-400 border-cyan-500/30',
  'bg-orange-500/20 text-orange-400 border-orange-500/30',
];

const getTagColor = (tag: string, index: number) => {
  let hash = 0;
  for (let i = 0; i < tag.length; i++) {
    hash = tag.charCodeAt(i) + ((hash << 5) - hash);
  }
  return DEFAULT_TAG_COLORS[Math.abs(hash) % DEFAULT_TAG_COLORS.length];
};

export const TagManager = forwardRef<HTMLDivElement, TagManagerProps>(
  (
    {
      experiments,
      selectedTags = [],
      onTagsChange,
      onTagClick,
      onTagCreate,
      onTagRename,
      onTagDelete,
      onFilterChange,
      mode = 'manage',
      showCounts = true,
      showSearch = true,
      showActions = true,
      maxTags,
      placeholder = 'Add tag...',
      className,
    },
    ref
  ) => {
    const [searchTerm, setSearchTerm] = useState('');
    const [editingTag, setEditingTag] = useState<string | null>(null);
    const [editValue, setEditValue] = useState('');
    const [showCreatePopover, setShowCreatePopover] = useState(false);
    const [newTagValue, setNewTagValue] = useState('');
    const [sortBy, setSortBy] = useState<'count' | 'name' | 'recent'>('count');
    const [sortOrder, setSortOrder] = useState<'asc' | 'desc'>('desc');

    const allTags = useMemo(() => {
      const tagMap = new Map<string, { count: number; experiments: StoredExperiment[]; lastUsed: number }>();

      experiments.forEach((exp) => {
        exp.tags.forEach((tag) => {
          const existing = tagMap.get(tag) || { count: 0, experiments: [], lastUsed: 0 };
          existing.count++;
          existing.experiments.push(exp);
          existing.lastUsed = Math.max(existing.lastUsed, exp.model.updatedAt);
          tagMap.set(tag, existing);
        });
      });

      return Array.from(tagMap.entries()).map(([name, data]) => ({
        name,
        count: data.count,
        experiments: data.experiments,
        lastUsed: data.lastUsed,
        color: getTagColor(name, data.count),
      }));
    }, [experiments]);

    const filteredTags = useMemo(() => {
      let result = allTags.filter((tag) =>
        tag.name.toLowerCase().includes(searchTerm.toLowerCase())
      );

      switch (sortBy) {
        case 'count':
          result.sort((a, b) => sortOrder === 'asc' ? a.count - b.count : b.count - a.count);
          break;
        case 'name':
          result.sort((a, b) => sortOrder === 'asc'
            ? a.name.localeCompare(b.name)
            : b.name.localeCompare(a.name));
          break;
        case 'recent':
          result.sort((a, b) => sortOrder === 'asc' ? a.lastUsed - b.lastUsed : b.lastUsed - a.lastUsed);
          break;
      }

      return result;
    }, [allTags, searchTerm, sortBy, sortOrder]);

    const isSelected = (tagName: string) => selectedTags.includes(tagName);
    const isTagLimitReached = Boolean(maxTags && selectedTags.length >= maxTags);

    const handleTagClick = useCallback((tagName: string) => {
      if (mode === 'filter') {
        onFilterChange?.(
          isSelected(tagName)
            ? selectedTags.filter((t) => t !== tagName)
            : [...selectedTags, tagName]
        );
      } else if (mode === 'select') {
        onTagsChange?.(
          isSelected(tagName)
            ? selectedTags.filter((t) => t !== tagName)
            : [...selectedTags, tagName]
        );
      }
      onTagClick?.(tagName);
    }, [mode, selectedTags, onTagsChange, onFilterChange, onTagClick]);

    const handleCreateTag = useCallback(() => {
      const trimmed = newTagValue.trim();
      if (!trimmed) return;
      if (allTags.some((t) => t.name.toLowerCase() === trimmed.toLowerCase())) return;

      onTagCreate?.(trimmed);
      setNewTagValue('');
      setShowCreatePopover(false);
    }, [newTagValue, allTags, onTagCreate]);

    const handleEditStart = useCallback((tagName: string) => {
      setEditingTag(tagName);
      setEditValue(tagName);
    }, []);

    const handleEditSave = useCallback(() => {
      if (!editingTag || !editValue.trim()) return;
      const trimmed = editValue.trim();
      if (trimmed === editingTag) {
        setEditingTag(null);
        return;
      }
      if (allTags.some((t) => t.name.toLowerCase() === trimmed.toLowerCase())) return;

      onTagRename?.(editingTag, trimmed);
      setEditingTag(null);
    }, [editingTag, editValue, allTags, onTagRename]);

    const handleEditCancel = useCallback(() => {
      setEditingTag(null);
      setEditValue('');
    }, []);

    const handleDeleteTag = useCallback((tagName: string) => {
      onTagDelete?.(tagName);
    }, [onTagDelete]);

    const handleKeyDown = useCallback((e: KeyboardEvent, tagName?: string) => {
      if (e.key === 'Enter') {
        if (editingTag) handleEditSave();
        else if (showCreatePopover) handleCreateTag();
      } else if (e.key === 'Escape') {
        if (editingTag) handleEditCancel();
        else setShowCreatePopover(false);
      }
    }, [editingTag, showCreatePopover, handleEditSave, handleEditCancel, handleCreateTag]);

    const dropdownItems = (tagName: string): DropdownItem[] => [
      {
        label: 'Rename',
        icon: <Edit2 className="h-3.5 w-3.5" />,
        onClick: () => handleEditStart(tagName),
      },
      {
        label: 'Copy name',
        icon: <Copy className="h-3.5 w-3.5" />,
        onClick: () => navigator.clipboard.writeText(tagName),
      },
      { label: '', divider: true },
      {
        label: 'Filter experiments',
        icon: <Filter className="h-3.5 w-3.5" />,
        onClick: () => onFilterChange?.([tagName]),
      },
      { label: '', divider: true },
      {
        label: 'Delete tag',
        icon: <Trash2 className="h-3.5 w-3.5" />,
        danger: true,
        onClick: () => handleDeleteTag(tagName),
      },
    ];

    const renderManageMode = () => (
      <div className="space-y-4">
        {/* Tag Input */}
        <div className="relative inline-block">
          <Button
            variant="outline"
            size="sm"
            leftIcon={<Plus className="h-3.5 w-3.5" />}
            className="w-full sm:w-auto"
            onClick={() => setShowCreatePopover(!showCreatePopover)}
          >
            Add Tag
          </Button>
          {showCreatePopover && (
            <div className="absolute left-0 top-full mt-2 z-50 w-72 rounded-lg border border-quanteon-border bg-quanteon-bg-elevated shadow-lg">
              <div className="p-3 space-y-3">
                <div>
                  <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">New Tag Name</label>
                  <Input
                    value={newTagValue}
                    onChange={(e) => setNewTagValue(e.target.value)}
                    onKeyDown={(e) => handleKeyDown(e)}
                    placeholder="Enter tag name..."
                    autoFocus
                    className="w-full"
                  />
                </div>
                <div className="flex justify-end gap-2 pt-2 border-t border-quanteon-border/50">
                  <Button variant="ghost" size="sm" onClick={() => setShowCreatePopover(false)}>
                    Cancel
                  </Button>
                  <Button size="sm" onClick={handleCreateTag} disabled={!newTagValue.trim()}>
                    Create
                  </Button>
                </div>
              </div>
            </div>
          )}
        </div>

        {/* Search & Sort */}
        {showSearch && (
          <div className="flex flex-col sm:flex-row gap-3 items-stretch sm:items-center">
            <div className="relative flex-1">
              <Search className="h-4 w-4 absolute left-3 top-1/2 -translate-y-1/2 text-quanteon-text-secondary" />
              <Input
                placeholder="Search tags..."
                value={searchTerm}
                onChange={(e) => setSearchTerm(e.target.value)}
                className="pl-9"
              />
            </div>
            <div className="flex items-center gap-2">
              <Select
                value={sortBy}
                onChange={(v: string | string[] | null) => setSortBy(v as any)}
                options={[
                  { value: 'count', label: 'By Count' },
                  { value: 'name', label: 'By Name' },
                  { value: 'recent', label: 'By Recent' },
                ]}
                size="sm"
                className="w-36"
              />
              <Button
                variant="ghost"
                size="sm"
                onClick={() => setSortOrder(sortOrder === 'asc' ? 'desc' : 'asc')}
                className="p-1.5"
                aria-label={sortOrder === 'asc' ? 'Sort descending' : 'Sort ascending'}
              >
                {sortOrder === 'asc' ? <ChevronUp className="h-4 w-4" /> : <ChevronDown className="h-4 w-4" />}
              </Button>
            </div>
          </div>
        )}

        {/* Tag List */}
        <div className="max-h-96 overflow-y-auto">
          {filteredTags.length === 0 ? (
            <div className="text-center py-12 text-quanteon-text-secondary">
              <Tag className="h-12 w-12 mx-auto text-quanteon-text-secondary/50 mb-4" />
              <p>No tags found. Click "Add Tag" to create one.</p>
            </div>
          ) : (
            <div className="flex flex-wrap gap-2 p-1">
              {filteredTags.map((tag, index) => (
                <div key={tag.name} className="relative">
                  {editingTag === tag.name ? (
                    <div className="flex items-center gap-2">
                      <Input
                        value={editValue}
                        onChange={(e) => setEditValue(e.target.value)}
                        onKeyDown={(e) => handleKeyDown(e, tag.name)}
                        onBlur={handleEditSave}
                        autoFocus
                        className="w-40 text-sm"
                      />
                      <Button variant="ghost" size="sm" onClick={handleEditSave} className="p-1.5">
                        <Check className="h-3.5 w-3.5" />
                      </Button>
                      <Button variant="ghost" size="sm" onClick={handleEditCancel} className="p-1.5">
                        <X className="h-3.5 w-3.5" />
                      </Button>
                    </div>
                  ) : (
                    <Badge
                      variant="outline"
                      className={cn(
                        'gap-1.5 cursor-pointer transition-all duration-200',
                        'hover:shadow-md',
                        tag.color,
                        isSelected(tag.name) && 'ring-2 ring-quanteon-primary'
                      )}
                      onClick={() => handleTagClick(tag.name)}
                    >
                      <Tag className="h-3 w-3 flex-shrink-0" />
                      <span className="font-medium truncate max-w-[150px]">{tag.name}</span>
                      {showCounts && (
                        <span className={cn(
                          'px-1.5 py-0.5 rounded text-[10px] font-mono',
                          isSelected(tag.name) ? 'bg-current text-white' : 'bg-quanteon-bg-secondary/50 text-quanteon-text-secondary'
                        )}>
                          {tag.count}
                        </span>
                      )}
                      {showActions && (
                        <Dropdown
                          items={dropdownItems(tag.name)}
                          trigger={
                            <button
                              type="button"
                              className="p-1 rounded hover:bg-quanteon-bg-secondary/50 text-quanteon-text-secondary/50 hover:text-quanteon-text-primary"
                            >
                              <MoreHorizontal className="h-3.5 w-3.5" />
                            </button>
                          }
                        />
                      )}
                    </Badge>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>

        {/* Selected Tags Summary */}
        {selectedTags.length > 0 && (
          <div className="pt-4 border-t border-quanteon-border/50">
            <div className="flex items-center justify-between mb-2">
              <span className="text-sm font-medium text-quanteon-text-secondary">
                Selected: {selectedTags.length} tag(s)
              </span>
              <Button variant="ghost" size="sm" onClick={() => onTagsChange?.([])}>
                Clear All
              </Button>
            </div>
            <div className="flex flex-wrap gap-1.5">
              {selectedTags.map((tag) => {
                const tagData = allTags.find((t) => t.name === tag);
                return (
                  <Badge
                    key={tag}
                    variant="primary"
                    size="sm"
                    removable
                    onRemove={() => onTagsChange?.(selectedTags.filter((t) => t !== tag))}
                    className={cn('gap-1', tagData?.color)}
                  >
                    <Tag className="h-3 w-3" />
                    {tag}
                  </Badge>
                );
              })}
            </div>
          </div>
        )}
      </div>
    );

    const renderFilterMode = () => (
      <div className="space-y-3">
        {showSearch && (
          <div className="relative">
            <Search className="h-4 w-4 absolute left-3 top-1/2 -translate-y-1/2 text-quanteon-text-secondary" />
            <Input
              placeholder="Filter tags..."
              value={searchTerm}
              onChange={(e) => setSearchTerm(e.target.value)}
              className="pl-9"
            />
          </div>
        )}
        <div className="max-h-64 overflow-y-auto">
          {filteredTags.length === 0 ? (
            <p className="text-center py-8 text-quanteon-text-secondary">No tags available</p>
          ) : (
            <div className="space-y-1.5">
              {filteredTags.map((tag) => (
                <label
                  key={tag.name}
                  className="flex items-center gap-3 p-2 rounded-lg hover:bg-quanteon-bg-secondary/50 cursor-pointer transition-colors"
                >
                  <Toggle
                    variant="checkbox"
                    checked={isSelected(tag.name)}
                    onChange={() => handleTagClick(tag.name)}
                    className="flex-shrink-0"
                  />
                  <span
                    className={cn(
                      'px-2 py-0.5 rounded text-xs font-medium',
                      tag.color
                    )}
                  >
                    {tag.name}
                  </span>
                  <span className="text-xs text-quanteon-text-secondary font-mono ml-auto">
                    {tag.count}
                  </span>
                </label>
              ))}
            </div>
          )}
        </div>
        {selectedTags.length > 0 && (
          <div className="pt-2 border-t border-quanteon-border/50 flex items-center justify-between">
            <span className="text-xs text-quanteon-text-secondary">
              {selectedTags.length} filter(s) active
            </span>
            <Button variant="ghost" size="sm" onClick={() => onFilterChange?.([])}>
              Clear Filters
            </Button>
          </div>
        )}
      </div>
    );

    const renderSelectMode = () => (
      <div className="space-y-3">
        <div className="relative">
          <Button
            variant="outline"
            size="sm"
            leftIcon={<Plus className="h-3.5 w-3.5" />}
            className="w-full"
            disabled={isTagLimitReached}
            onClick={() => setShowCreatePopover(!showCreatePopover)}
          >
            {isTagLimitReached ? `Max ${maxTags} tags` : 'Add Tag'}
          </Button>
          {showCreatePopover && (
            <div className="absolute left-0 top-full mt-2 z-50 w-full rounded-lg border border-quanteon-border bg-quanteon-bg-elevated shadow-lg">
              <div className="p-3 space-y-3">
                <div>
                  <label className="block text-xs font-medium text-quanteon-text-secondary mb-1">New Tag Name</label>
                  <Input
                    value={newTagValue}
                    onChange={(e) => setNewTagValue(e.target.value)}
                    onKeyDown={(e) => handleKeyDown(e)}
                    placeholder={placeholder}
                    autoFocus
                    className="w-full"
                  />
                </div>
                <div className="flex justify-end gap-2 pt-2 border-t border-quanteon-border/50">
                  <Button variant="ghost" size="sm" onClick={() => setShowCreatePopover(false)}>
                    Cancel
                  </Button>
                  <Button size="sm" onClick={handleCreateTag} disabled={!newTagValue.trim() || isTagLimitReached}>
                    Add
                  </Button>
                </div>
              </div>
            </div>
          )}
        </div>

        <div className="max-h-64 overflow-y-auto">
          {filteredTags.length === 0 && searchTerm ? (
            <div className="text-center py-4">
              <p className="text-sm text-quanteon-text-secondary mb-2">No matching tags</p>
              <Button variant="secondary" size="sm" onClick={handleCreateTag} disabled={!newTagValue.trim() || isTagLimitReached}>
                <Plus className="h-3.5 w-3.5 mr-1.5" />
                Create "{newTagValue}"
              </Button>
            </div>
          ) : filteredTags.length === 0 ? (
            <p className="text-center py-8 text-quanteon-text-secondary">No tags available. Create one above.</p>
          ) : (
            <div className="flex flex-wrap gap-2">
              {filteredTags.map((tag) => {
                const tagDisabled = !isSelected(tag.name) && isTagLimitReached;
                return (
                  <Badge
                    key={tag.name}
                    variant={isSelected(tag.name) ? 'primary' : 'outline'}
                    size="sm"
                    className={cn(
                      'cursor-pointer gap-1.5',
                      tag.color,
                      isSelected(tag.name) && 'ring-2 ring-quanteon-primary',
                      tagDisabled && 'opacity-50 pointer-events-none',
                    )}
                    onClick={() => {
                      if (!tagDisabled) handleTagClick(tag.name);
                    }}
                  >
                    <Tag className="h-3 w-3" />
                    {tag.name}
                    {showCounts && (
                      <span className={cn(
                        'px-1.5 py-0.5 rounded text-[10px] font-mono',
                        isSelected(tag.name) ? 'bg-current/20' : 'bg-quanteon-bg-secondary/50'
                      )}>
                        {tag.count}
                      </span>
                    )}
                  </Badge>
                );
              })}
            </div>
          )}
        </div>

        {selectedTags.length > 0 && (
          <div className="pt-2 border-t border-quanteon-border/50">
            <div className="flex flex-wrap gap-1.5">
              {selectedTags.map((tag) => (
                <Badge
                  key={tag}
                  variant="primary"
                  size="sm"
                  removable
                  onRemove={() => onTagsChange?.(selectedTags.filter((t) => t !== tag))}
                  className={cn('gap-1', allTags.find((t) => t.name === tag)?.color)}
                >
                  <Tag className="h-3 w-3" />
                  {tag}
                </Badge>
              ))}
            </div>
          </div>
        )}
      </div>
    );

    return (
      <div ref={ref} className={cn('space-y-4', className)}>
        {mode === 'manage' && renderManageMode()}
        {mode === 'filter' && renderFilterMode()}
        {mode === 'select' && renderSelectMode()}
      </div>
    );
  }
);

TagManager.displayName = 'TagManager';

// Convenience components for common use cases
export const TagFilter = forwardRef<HTMLDivElement, Omit<TagManagerProps, 'mode'>>(
  (props, ref) => <TagManager ref={ref} {...props} mode="filter" />,
);

TagFilter.displayName = 'TagFilter';

export const TagSelector = forwardRef<HTMLDivElement, Omit<TagManagerProps, 'mode'>>(
  (props, ref) => <TagManager ref={ref} {...props} mode="select" />,
);

TagSelector.displayName = 'TagSelector';

export const TagEditor = forwardRef<HTMLDivElement, Omit<TagManagerProps, 'mode'>>(
  (props, ref) => <TagManager ref={ref} {...props} mode="manage" />,
);

TagEditor.displayName = 'TagEditor';
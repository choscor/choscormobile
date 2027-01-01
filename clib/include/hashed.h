#pragma once

#include <functional>
#include <initializer_list>
#include <memory>
#include <utility>
#include <vector>

namespace std
{

template<typename Key, typename Item, typename Hash, const Key& (*KeyOf)(const Item&)>
class hashed
{
    struct Node
    {
        Item item;
        size_t code;
        Node* next;
    };

public:
    template<typename T>
    class cursor
    {
    public:
        cursor(const hashed* all, size_t place, Node* node)
            : all(all)
            , place(place)
            , node(node)
        {
        }
        T& operator*() const
        {
            return node->item;
        }
        T* operator->() const
        {
            return &node->item;
        }
        cursor& operator++()
        {
            node = node->next;
            while (node == nullptr && ++place < all->buckets.size())
                node = all->buckets[place];
            return *this;
        }
        bool operator==(const cursor& other) const
        {
            return node == other.node;
        }
        bool operator!=(const cursor& other) const
        {
            return node != other.node;
        }

    private:
        const hashed* all;
        size_t place;
        Node* node;
    };
    using iterator = cursor<Item>;
    using const_iterator = cursor<const Item>;

    hashed() = default;
    hashed(initializer_list<Item> items)
    {
        for (const Item& item : items)
            insert(item);
    }
    hashed(const hashed& other)
    {
        for (const Item& item : other)
            insert(item);
    }
    hashed(hashed&& other) noexcept
        : buckets(std::move(other.buckets))
        , count(exchange(other.count, 0))
    {
    }
    hashed& operator=(hashed other) noexcept
    {
        buckets.swap(other.buckets);
        swap(count, other.count);
        return *this;
    }
    ~hashed()
    {
        clear();
    }

    size_t size() const noexcept
    {
        return count;
    }
    bool empty() const noexcept
    {
        return count == 0;
    }
    void clear() noexcept
    {
        for (Node*& first : buckets)
            while (first != nullptr)
                delete exchange(first, first->next);
        count = 0;
    }

    iterator begin()
    {
        return first<Item>();
    }
    iterator end()
    {
        return {this, 0, nullptr};
    }
    const_iterator begin() const
    {
        return first<const Item>();
    }
    const_iterator end() const
    {
        return {this, 0, nullptr};
    }
    iterator find(const Key& key)
    {
        return seek<Item>(key);
    }
    const_iterator find(const Key& key) const
    {
        return seek<const Item>(key);
    }
    size_t count_of(const Key& key) const
    {
        return find(key) == end() ? 0 : 1;
    }

    pair<iterator, bool> insert(Item item)
    {
        const size_t code = Hash()(KeyOf(item));
        iterator known = find(KeyOf(item));
        if (known != end())
            return {known, false};
        if (count >= buckets.size())
            widen();
        Node*& first = buckets[code % buckets.size()];
        first = new Node{std::move(item), code, first};
        ++count;
        return {iterator(this, code % buckets.size(), first), true};
    }

private:
    template<typename T>
    cursor<T> first() const
    {
        for (size_t place = 0; place < buckets.size(); ++place)
            if (buckets[place] != nullptr)
                return {this, place, buckets[place]};
        return {this, 0, nullptr};
    }
    template<typename T>
    cursor<T> seek(const Key& key) const
    {
        if (count == 0)
            return {this, 0, nullptr};
        const size_t code = Hash()(key);
        for (Node* node = buckets[code % buckets.size()]; node != nullptr; node = node->next)
            if (node->code == code && KeyOf(node->item) == key)
                return {this, code % buckets.size(), node};
        return {this, 0, nullptr};
    }
    void widen()
    {
        vector<Node*> wider(buckets.empty() ? 8 : buckets.size() * 2, nullptr);
        for (Node* first : buckets)
            while (first != nullptr)
            {
                Node* node = exchange(first, first->next);
                node->next = exchange(wider[node->code % wider.size()], node);
            }
        buckets.swap(wider);
    }

    vector<Node*> buckets;
    size_t count = 0;
};

}

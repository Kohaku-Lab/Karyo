from karyo.creature import Session

class MyStorage:
    def __init__(self):
        self.kept, self.states = [], {}

    def write(self, rows, states):
        self.kept += rows
        for name, key, value in states:
            self.states[name, key] = value

    def rows(self, after):
        return [row for row in self.kept if row[0] > after]

    def state(self, name, key):
        return self.states.get((name, key))

storage = MyStorage()
session = Session(storage)
session.writer("ann").write("note", text="moved the fern")
session.commit()
print(Session(storage).rows("ann")[0]["text"])
